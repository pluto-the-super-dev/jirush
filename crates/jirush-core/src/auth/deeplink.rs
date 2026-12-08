use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use tracing::{debug, warn};
use url::Url;

use crate::error::JirushError;

pub const CUSTOM_SCHEME: &str = "jirush";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLinkPayload {
    BrokerTokens {
        state: String,
        access_token: String,
        refresh_token: String,
        expires_in: i64,
    },
    OAuthCode {
        state: String,
        code: String,
    },
    FocusOnly,
}

#[derive(Debug, Deserialize)]
struct BrokerTokenBundle {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default = "default_expires_in")]
    expires_in: i64,
}

fn default_expires_in() -> i64 {
    3600
}

/// Decodes a `jirush://...` URI received from OS protocol invocation or forwarded HTTP loopback.
pub fn parse_deeplink_uri(uri: &str) -> Result<DeepLinkPayload, JirushError> {
    let parsed = Url::parse(uri).map_err(|e| JirushError::InvalidUrl(e.to_string()))?;
    if parsed.scheme() != CUSTOM_SCHEME {
        return Err(JirushError::InvalidUrl(format!(
            "Unsupported scheme: {}",
            parsed.scheme()
        )));
    }

    let host = parsed.host_str().unwrap_or("");
    let path = parsed.path();
    if (host == "open" || host == "focus") && (path.is_empty() || path == "/") {
        return Ok(DeepLinkPayload::FocusOnly);
    }

    let mut state: Option<String> = None;
    let mut code: Option<String> = None;
    let mut payload_b64: Option<String> = None;
    let mut err_desc: Option<String> = None;

    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "state" => state = Some(v.into_owned()),
            "code" => code = Some(v.into_owned()),
            "payload" => payload_b64 = Some(v.into_owned()),
            "error" | "error_description" => err_desc = Some(v.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = err_desc {
        return Err(JirushError::TokenRefreshFailed(err));
    }

    if let Some(raw_b64) = payload_b64 {
        let bytes = URL_SAFE_NO_PAD
            .decode(raw_b64.as_bytes())
            .map_err(|e| JirushError::InvalidUrl(format!("Invalid broker payload: {e}")))?;
        let bundle: BrokerTokenBundle = serde_json::from_slice(&bytes)?;
        return Ok(DeepLinkPayload::BrokerTokens {
            state: state.unwrap_or_default(),
            access_token: bundle.access_token,
            refresh_token: bundle.refresh_token.unwrap_or_default(),
            expires_in: bundle.expires_in,
        });
    }

    if let Some(auth_code) = code {
        return Ok(DeepLinkPayload::OAuthCode {
            state: state.unwrap_or_default(),
            code: auth_code,
        });
    }

    Ok(DeepLinkPayload::FocusOnly)
}

/// Decodes a raw base64url broker payload string directly (used for HTTP `/broker-callback`).
pub fn decode_broker_payload(
    payload_b64: &str,
    state: String,
) -> Result<DeepLinkPayload, JirushError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(payload_b64.as_bytes())
        .map_err(|e| JirushError::InvalidUrl(format!("Invalid broker payload: {e}")))?;
    let bundle: BrokerTokenBundle = serde_json::from_slice(&bytes)?;
    Ok(DeepLinkPayload::BrokerTokens {
        state,
        access_token: bundle.access_token,
        refresh_token: bundle.refresh_token.unwrap_or_default(),
        expires_in: bundle.expires_in,
    })
}

/// Checks if the current process was launched via a `jirush://` URI and forwards it to the
/// primary running instance on `127.0.0.1:{port}`. Returns `true` if forwarded cleanly.
pub fn try_forward_deeplink_arg(port: u16) -> bool {
    let Some(arg) = std::env::args().nth(1) else {
        return false;
    };
    if !arg.starts_with("jirush://") {
        return false;
    }

    let addr: SocketAddr = format!("127.0.0.1:{port}")
        .parse()
        .expect("valid loopback addr");
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(1500)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));

    let encoded: String = url::form_urlencoded::byte_serialize(arg.as_bytes()).collect();
    let req = format!(
        "GET /deeplink?uri={encoded} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }

    let mut resp = [0u8; 128];
    match stream.read(&mut resp) {
        Ok(n) if n > 0 => {
            let head = String::from_utf8_lossy(&resp[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

/// Best-effort registration of the `jirush://` custom URL protocol for the current user
/// so browsers can automatically re-open/focus Jirush after login.
pub fn register_protocol_handler() {
    #[cfg(target_os = "windows")]
    register_windows_protocol();

    #[cfg(target_os = "linux")]
    register_linux_protocol();
}

#[cfg(target_os = "windows")]
fn register_windows_protocol() {
    use std::process::Command;

    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_str = exe.display().to_string();
    let cmd_value = format!("\"{exe_str}\" \"%1\"");

    let steps: &[(&str, &[&str])] = &[
        (
            r"HKCU\Software\Classes\jirush",
            &["/ve", "/t", "REG_SZ", "/d", "URL:Jirush Protocol", "/f"],
        ),
        (
            r"HKCU\Software\Classes\jirush",
            &["/v", "URL Protocol", "/t", "REG_SZ", "/d", "", "/f"],
        ),
        (
            r"HKCU\Software\Classes\jirush\DefaultIcon",
            &["/ve", "/t", "REG_SZ", "/d", &exe_str, "/f"],
        ),
        (
            r"HKCU\Software\Classes\jirush\shell\open\command",
            &["/ve", "/t", "REG_SZ", "/d", &cmd_value, "/f"],
        ),
    ];

    for (key, args) in steps {
        match Command::new("reg").arg("add").arg(key).args(*args).output() {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                warn!(
                    "Failed registering jirush:// protocol ({key}): {}",
                    String::from_utf8_lossy(&out.stderr)
                );
                return;
            }
            Err(e) => {
                warn!("Unable to invoke reg.exe for jirush:// protocol: {e}");
                return;
            }
        }
    }
    debug!("Registered HKCU jirush:// URL protocol -> {exe_str}");
}

#[cfg(target_os = "linux")]
fn register_linux_protocol() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dirs) = directories::BaseDirs::new() else {
        return;
    };
    let apps_dir = dirs.data_dir().join("applications");
    if std::fs::create_dir_all(&apps_dir).is_err() {
        return;
    }
    let desktop_path = apps_dir.join("jirush.desktop");
    let contents = format!(
        "[Desktop Entry]\nName=Jirush\nExec=\"{}\" %u\nType=Application\nTerminal=false\nMimeType=x-scheme-handler/jirush;\n",
        exe.display()
    );
    if let Err(e) = std::fs::write(&desktop_path, contents) {
        warn!("Failed writing {}: {e}", desktop_path.display());
        return;
    }
    let _ = std::process::Command::new("xdg-mime")
        .args(["default", "jirush.desktop", "x-scheme-handler/jirush"])
        .output();
    debug!("Registered Linux x-scheme-handler/jirush");
}
