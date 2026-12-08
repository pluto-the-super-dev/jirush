use std::sync::Arc;
use std::time::Duration;

use reqwest::{Method, Response};
use serde_json::Value;

use crate::auth::AuthManager;
use crate::error::JirushError;
use crate::models::{AuthKind, JiraSite};

pub const ATLASSIAN_CLOUD_PROXY_BASE: &str = "https://api.atlassian.com/ex/jira";

/// Cloneable async Jira REST API v3 & Agile API v1 client.
#[derive(Clone)]
pub struct JiraClient {
    http: reqwest::Client,
    auth: Arc<AuthManager>,
    site: JiraSite,
    base_url_override: Option<String>,
}

impl JiraClient {
    pub fn new(http: reqwest::Client, auth: Arc<AuthManager>, site: JiraSite) -> Self {
        Self {
            http,
            auth,
            site,
            base_url_override: None,
        }
    }

    pub fn with_base_url_override(mut self, base_url: impl Into<String>) -> Self {
        self.base_url_override = Some(base_url.into());
        self
    }

    pub fn site(&self) -> &JiraSite {
        &self.site
    }

    pub fn auth(&self) -> &Arc<AuthManager> {
        &self.auth
    }

    /// Resolves the Jira REST API root URL depending on OAuth 2.0 vs API Token auth.
    pub fn resolved_base_url(&self) -> Result<String, JirushError> {
        if let Some(overridden) = &self.base_url_override {
            return Ok(overridden.trim_end_matches('/').to_string());
        }

        match self.auth.auth_kind() {
            AuthKind::OAuth2 => {
                let cloud_id = self.site.cloud_id.as_deref().ok_or_else(|| {
                    JirushError::InvalidUrl("OAuth site is missing cloud_id".to_string())
                })?;
                Ok(format!("{ATLASSIAN_CLOUD_PROXY_BASE}/{cloud_id}"))
            }
            AuthKind::ApiToken => Ok(self.site.url.trim_end_matches('/').to_string()),
        }
    }

    pub async fn request_json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, JirushError> {
        let base = self.resolved_base_url()?;
        let url = format!("{base}{path}");
        let mut force_refresh = false;
        let mut refreshed_on_401 = false;
        let mut attempt = 0u32;
        const MAX_RETRIES: u32 = 3;

        loop {
            let auth_header = self.auth.get_authorization_header(force_refresh).await?;
            force_refresh = false;
            let mut req = self
                .http
                .request(method.clone(), &url)
                .header("Authorization", auth_header)
                .header("Accept", "application/json");

            if let Some(json_body) = body {
                req = req.json(json_body);
            }

            let resp = req.send().await?;
            let status = resp.status().as_u16();

            if status == 401 && !refreshed_on_401 && self.auth.auth_kind() == AuthKind::OAuth2 {
                refreshed_on_401 = true;
                force_refresh = true;
                continue;
            }

            if status == 429 && attempt < MAX_RETRIES {
                let wait_secs = parse_retry_after(&resp).unwrap_or(1 << attempt).min(15);
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(wait_secs)).await;
                continue;
            }

            if matches!(status, 502..=504) && attempt < MAX_RETRIES {
                let wait_ms = 250 * (1u64 << attempt);
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(wait_ms)).await;
                continue;
            }

            return decode_response(resp).await;
        }
    }
}

fn parse_retry_after(resp: &Response) -> Option<u64> {
    resp.headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
}

async fn decode_response(resp: Response) -> Result<Value, JirushError> {
    let status = resp.status();
    let retry_after = parse_retry_after(&resp);
    let text = resp.text().await?;

    if status.as_u16() == 429 {
        return Err(JirushError::RateLimited {
            retry_after_secs: retry_after.unwrap_or(5),
        });
    }

    if !status.is_success() {
        let parsed: Option<Value> = serde_json::from_str(&text).ok();
        let mut error_messages = Vec::new();
        if let Some(val) = &parsed {
            if let Some(arr) = val.get("errorMessages").and_then(Value::as_array) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        error_messages.push(s.to_string());
                    }
                }
            }
            if let Some(errs) = val.get("errors").and_then(Value::as_object) {
                for (field, msg) in errs {
                    if let Some(s) = msg.as_str() {
                        error_messages.push(format!("{field}: {s}"));
                    }
                }
            }
        }
        let message = parsed
            .as_ref()
            .and_then(|v| v.get("message").and_then(Value::as_str))
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                if text.is_empty() {
                    status
                        .canonical_reason()
                        .unwrap_or("HTTP Error")
                        .to_string()
                } else {
                    text
                }
            });

        return Err(JirushError::ApiError {
            status: status.as_u16(),
            message,
            error_messages,
        });
    }

    if text.trim().is_empty() {
        return Ok(Value::Null);
    }

    let val: Value = serde_json::from_str(&text)?;
    Ok(val)
}
