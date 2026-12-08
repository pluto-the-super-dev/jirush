use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use rand::RngCore;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::watch;
use url::Url;

use crate::auth::deeplink::{DeepLinkPayload, decode_broker_payload, parse_deeplink_uri};
use crate::auth::keyring_store::OAuthTokens;
use crate::error::JirushError;
use crate::models::JiraSite;

pub const DEFAULT_ATLASSIAN_AUTH_BASE: &str = "https://auth.atlassian.com";
pub const DEFAULT_ATLASSIAN_API_BASE: &str = "https://api.atlassian.com";

pub const JIRA_OAUTH_SCOPES: &[&str] = &[
    "read:jira-work",
    "write:jira-work",
    "read:jira-user",
    "read:board-scope:jira-software",
    "read:sprint:jira-software",
    "offline_access",
];

#[derive(Debug, Clone)]
pub struct OAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub callback_port: u16,
    pub auth_base_url: String,
    pub api_base_url: String,
}

impl OAuthConfig {
    pub fn new(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
        callback_port: u16,
    ) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            callback_port,
            auth_base_url: DEFAULT_ATLASSIAN_AUTH_BASE.to_string(),
            api_base_url: DEFAULT_ATLASSIAN_API_BASE.to_string(),
        }
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.callback_port)
    }

    pub fn authorize_url(&self, state: &str) -> Result<String, JirushError> {
        let mut url = Url::parse(&format!(
            "{}/authorize",
            self.auth_base_url.trim_end_matches('/')
        ))
        .map_err(|e| JirushError::InvalidUrl(e.to_string()))?;

        let scopes = JIRA_OAUTH_SCOPES.join(" ");
        url.query_pairs_mut()
            .append_pair("audience", "api.atlassian.com")
            .append_pair("client_id", &self.client_id)
            .append_pair("scope", &scopes)
            .append_pair("redirect_uri", &self.redirect_uri())
            .append_pair("state", state)
            .append_pair("response_type", "code")
            .append_pair("prompt", "consent");
        Ok(url.to_string())
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default = "default_expires_in")]
    expires_in: i64,
}

fn default_expires_in() -> i64 {
    3600
}

#[derive(Debug, Deserialize)]
struct AccessibleResource {
    id: String,
    name: String,
    url: String,
    #[serde(default, rename = "avatarUrl")]
    avatar_url: Option<String>,
}

pub fn generate_csrf_state() -> String {
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Zero-key magic browser login via an Auth Broker (e.g., Cloudflare Worker).
/// Opens `{broker_url}/login?state=...&port=...&scheme=jirush` in the default browser and waits for
/// either a direct loopback `/broker-callback` or a forwarded `jirush://` deep link.
pub async fn run_broker_login(
    http: &reqwest::Client,
    broker_url: &str,
    callback_port: u16,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(OAuthTokens, Vec<JiraSite>), JirushError> {
    let state = generate_csrf_state();
    let bind_addr = format!("127.0.0.1:{callback_port}");
    let listener = TcpListener::bind(&bind_addr).await?;
    let actual_port = listener.local_addr()?.port();

    let clean_broker = broker_url.trim().trim_end_matches('/').to_string();
    let mut login_url = Url::parse(&format!("{clean_broker}/login"))
        .map_err(|e| JirushError::InvalidUrl(e.to_string()))?;
    login_url
        .query_pairs_mut()
        .append_pair("state", &state)
        .append_pair("port", &actual_port.to_string())
        .append_pair("scheme", "jirush");

    open::that(login_url.as_str()).map_err(|e| {
        JirushError::Io(std::io::Error::other(format!(
            "Failed to open system browser: {e}"
        )))
    })?;

    let payload = wait_for_callback(listener, &state, &mut cancel_rx).await?;
    match payload {
        DeepLinkPayload::BrokerTokens {
            access_token,
            refresh_token,
            expires_in,
            ..
        } => {
            let tokens = OAuthTokens {
                access_token,
                refresh_token,
                expires_at: Utc::now() + chrono::Duration::seconds(expires_in),
                client_id: String::new(),
                client_secret: String::new(),
                broker_url: Some(clean_broker),
            };
            let sites =
                fetch_accessible_resources(http, DEFAULT_ATLASSIAN_API_BASE, &tokens.access_token)
                    .await?;
            Ok((tokens, sites))
        }
        _ => Err(JirushError::TokenRefreshFailed(
            "Broker callback did not include tokens.".into(),
        )),
    }
}

/// Runs the direct Atlassian OAuth 2.0 (3LO) browser authorization flow using a local loopback server
/// plus automatic `jirush://open` app re-focus fallback.
pub async fn run_oauth_login(
    http: &reqwest::Client,
    config: &OAuthConfig,
    mut cancel_rx: watch::Receiver<bool>,
) -> Result<(OAuthTokens, Vec<JiraSite>), JirushError> {
    let state = generate_csrf_state();
    let bind_addr = format!("127.0.0.1:{}", config.callback_port);
    let listener = TcpListener::bind(&bind_addr).await?;
    let actual_port = listener.local_addr()?.port();

    let mut effective_cfg = config.clone();
    effective_cfg.callback_port = actual_port;

    let auth_url = effective_cfg.authorize_url(&state)?;
    open::that(&auth_url).map_err(|e| {
        JirushError::Io(std::io::Error::other(format!(
            "Failed to open system browser: {e}"
        )))
    })?;

    let payload = wait_for_callback(listener, &state, &mut cancel_rx).await?;
    let code = match payload {
        DeepLinkPayload::OAuthCode { code, .. } => code,
        _ => {
            return Err(JirushError::TokenRefreshFailed(
                "OAuth callback did not include authorization code.".into(),
            ));
        }
    };
    let tokens = exchange_authorization_code(http, &effective_cfg, &code).await?;
    let sites =
        fetch_accessible_resources(http, &effective_cfg.api_base_url, &tokens.access_token).await?;

    Ok((tokens, sites))
}

async fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
    cancel_rx: &mut watch::Receiver<bool>,
) -> Result<DeepLinkPayload, JirushError> {
    let deadline = tokio::time::sleep(Duration::from_secs(180));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = &mut deadline => {
                return Err(JirushError::OAuthTimeout);
            }
            changed = cancel_rx.changed() => {
                if changed.is_ok() && *cancel_rx.borrow() {
                    return Err(JirushError::OAuthCancelled);
                }
            }
            accept_res = listener.accept() => {
                let (mut stream, _) = accept_res?;
                let mut buf = vec![0u8; 16384];
                let n = stream.read(&mut buf).await?;
                if n == 0 {
                    continue;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let Some(first_line) = req.lines().next() else {
                    continue;
                };
                let target = first_line.split_whitespace().nth(1).unwrap_or("/");
                if target.starts_with("/favicon") {
                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await;
                    continue;
                }

                let parsed = Url::parse(&format!("http://127.0.0.1{target}"))
                    .map_err(|e| JirushError::InvalidUrl(e.to_string()))?;

                // 1) Forwarded deep-link URI from OS `jirush://` protocol invocation
                if parsed.path() == "/deeplink" {
                    let uri = parsed
                        .query_pairs()
                        .find(|(k, _)| k == "uri")
                        .map(|(_, v)| v.into_owned())
                        .unwrap_or_default();
                    match parse_deeplink_uri(&uri) {
                        Ok(DeepLinkPayload::FocusOnly) => {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").await;
                            let _ = stream.shutdown().await;
                            continue;
                        }
                        Ok(payload) => {
                            let st = match &payload {
                                DeepLinkPayload::BrokerTokens { state, .. } => state.as_str(),
                                DeepLinkPayload::OAuthCode { state, .. } => state.as_str(),
                                DeepLinkPayload::FocusOnly => "",
                            };
                            if st != expected_state {
                                let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 14\r\nConnection: close\r\n\r\nstate mismatch").await;
                                let _ = stream.shutdown().await;
                                return Err(JirushError::OAuthStateMismatch);
                            }
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").await;
                            let _ = stream.shutdown().await;
                            return Ok(payload);
                        }
                        Err(err) => {
                            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 5\r\nConnection: close\r\n\r\nerror").await;
                            let _ = stream.shutdown().await;
                            return Err(err);
                        }
                    }
                }

                // 2) Direct HTTP callback (either Atlassian `/callback?code=...` or Broker `/broker-callback?payload=...`)
                let mut code: Option<String> = None;
                let mut payload_b64: Option<String> = None;
                let mut state: Option<String> = None;
                let mut err_desc: Option<String> = None;

                for (k, v) in parsed.query_pairs() {
                    match k.as_ref() {
                        "code" => code = Some(v.into_owned()),
                        "payload" => payload_b64 = Some(v.into_owned()),
                        "state" => state = Some(v.into_owned()),
                        "error" | "error_description" => err_desc = Some(v.into_owned()),
                        _ => {}
                    }
                }

                if let Some(err) = err_desc {
                    let html = callback_html(false, &format!("Authorization denied: {err}"));
                    write_http_html(&mut stream, "400 Bad Request", &html).await;
                    return Err(JirushError::TokenRefreshFailed(err));
                }

                if state.as_deref() != Some(expected_state) {
                    let html = callback_html(false, "State mismatch. Please retry login from Jirush.");
                    write_http_html(&mut stream, "400 Bad Request", &html).await;
                    return Err(JirushError::OAuthStateMismatch);
                }

                if let Some(b64) = payload_b64 {
                    let decoded = decode_broker_payload(&b64, state.unwrap_or_default())?;
                    let html = callback_html(true, "You are signed in! Returning to Jirush...");
                    write_http_html(&mut stream, "200 OK", &html).await;
                    return Ok(decoded);
                }

                if let Some(auth_code) = code {
                    let html = callback_html(true, "You are signed in! Returning to Jirush...");
                    write_http_html(&mut stream, "200 OK", &html).await;
                    return Ok(DeepLinkPayload::OAuthCode {
                        state: state.unwrap_or_default(),
                        code: auth_code,
                    });
                }
            }
        }
    }
}

async fn write_http_html(stream: &mut tokio::net::TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn callback_html(ok: bool, message: &str) -> String {
    let badge_bg = if ok { "#DCFFF1" } else { "#FFECEB" };
    let badge_fg = if ok { "#216E4E" } else { "#AE2E24" };
    let badge_text = if ok { "CONNECTED" } else { "FAILED" };
    let auto_open_script = if ok {
        r#"<script>setTimeout(function(){ window.location.href = "jirush://open"; }, 120);</script>"#
    } else {
        ""
    };
    let action_btn = if ok {
        r#"<a class="btn" href="jirush://open">Open Jirush App</a>"#
    } else {
        ""
    };
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Jirush — Atlassian Auth</title>
<style>
body{{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;background:#F7F8F9;color:#172B4D;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;}}
.card{{background:#fff;border:1px solid #DCDFE4;border-radius:8px;padding:32px;max-width:420px;text-align:center;box-shadow:0 4px 12px rgba(9,30,66,.08);}}
.badge{{display:inline-block;padding:3px 8px;border-radius:3px;font-size:11px;font-weight:700;background:{badge_bg};color:{badge_fg};margin-bottom:16px;}}
h1{{font-size:20px;margin:0 0 10px;}}
p{{font-size:14px;color:#44546F;line-height:1.5;margin:0 0 18px;}}
.btn{{display:inline-block;background:#0C66E4;color:#fff;text-decoration:none;font-weight:600;font-size:14px;padding:10px 18px;border-radius:4px;}}
.btn:hover{{background:#0055CC;}}
</style>{auto_open_script}</head><body><div class="card"><span class="badge">{badge_text}</span><h1>Jirush Desktop</h1><p>{message}</p>{action_btn}</div></body></html>"#
    )
}

pub async fn exchange_authorization_code(
    http: &reqwest::Client,
    config: &OAuthConfig,
    code: &str,
) -> Result<OAuthTokens, JirushError> {
    let url = format!("{}/oauth/token", config.auth_base_url.trim_end_matches('/'));
    let resp = http
        .post(&url)
        .json(&json!({
            "grant_type": "authorization_code",
            "client_id": config.client_id,
            "client_secret": config.client_secret,
            "code": code,
            "redirect_uri": config.redirect_uri(),
        }))
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(JirushError::ApiError {
            status,
            message: format!("OAuth token exchange failed: {txt}"),
            error_messages: Vec::new(),
        });
    }

    let parsed: TokenResponse = resp.json().await?;
    Ok(OAuthTokens {
        access_token: parsed.access_token,
        refresh_token: parsed.refresh_token.unwrap_or_default(),
        expires_at: Utc::now() + chrono::Duration::seconds(parsed.expires_in),
        client_id: config.client_id.clone(),
        client_secret: config.client_secret.clone(),
        broker_url: None,
    })
}

pub async fn refresh_access_token(
    http: &reqwest::Client,
    auth_base_url: &str,
    current: &OAuthTokens,
) -> Result<OAuthTokens, JirushError> {
    if current.refresh_token.is_empty() {
        return Err(JirushError::TokenRefreshFailed(
            "Missing refresh_token; please sign in again.".into(),
        ));
    }

    let resp = if let Some(broker) = current
        .broker_url
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        let url = format!("{}/refresh", broker.trim_end_matches('/'));
        http.post(&url)
            .json(&json!({
                "refresh_token": current.refresh_token,
            }))
            .send()
            .await?
    } else {
        let url = format!("{}/oauth/token", auth_base_url.trim_end_matches('/'));
        http.post(&url)
            .json(&json!({
                "grant_type": "refresh_token",
                "client_id": current.client_id,
                "client_secret": current.client_secret,
                "refresh_token": current.refresh_token,
            }))
            .send()
            .await?
    };

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(JirushError::TokenRefreshFailed(format!(
            "HTTP {status}: {txt}"
        )));
    }

    let parsed: TokenResponse = resp.json().await?;
    Ok(OAuthTokens {
        access_token: parsed.access_token,
        // Atlassian rotates refresh tokens on every refresh; fall back only if server omitted it.
        refresh_token: parsed
            .refresh_token
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| current.refresh_token.clone()),
        expires_at: Utc::now() + chrono::Duration::seconds(parsed.expires_in),
        client_id: current.client_id.clone(),
        client_secret: current.client_secret.clone(),
        broker_url: current.broker_url.clone(),
    })
}

pub async fn fetch_accessible_resources(
    http: &reqwest::Client,
    api_base_url: &str,
    access_token: &str,
) -> Result<Vec<JiraSite>, JirushError> {
    let url = format!(
        "{}/oauth/token/accessible-resources",
        api_base_url.trim_end_matches('/')
    );
    let resp = http.get(&url).bearer_auth(access_token).send().await?;
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let txt = resp.text().await.unwrap_or_default();
        return Err(JirushError::ApiError {
            status,
            message: format!("Failed to fetch accessible resources: {txt}"),
            error_messages: Vec::new(),
        });
    }

    let resources: Vec<AccessibleResource> = resp.json().await?;
    Ok(resources
        .into_iter()
        .map(|r| JiraSite {
            cloud_id: Some(r.id),
            name: r.name,
            url: r.url,
            avatar_url: r.avatar_url,
        })
        .collect())
}
