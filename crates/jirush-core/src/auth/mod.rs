pub mod deeplink;
pub mod keyring_store;
pub mod oauth;

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{Duration, Utc};
use tokio::sync::Mutex;

use crate::auth::keyring_store::{CredentialStore, OAuthTokens, SecretBundle};
use crate::auth::oauth::{DEFAULT_ATLASSIAN_AUTH_BASE, refresh_access_token};
use crate::error::JirushError;
use crate::models::AuthKind;

/// Coordinates credentials and guarantees single-flight OAuth refresh token rotation.
pub struct AuthManager {
    account_id: String,
    auth_kind: AuthKind,
    store: Arc<dyn CredentialStore>,
    http: reqwest::Client,
    auth_base_url: String,
    refresh_mutex: Arc<Mutex<()>>,
}

impl AuthManager {
    pub fn new(
        account_id: impl Into<String>,
        auth_kind: AuthKind,
        store: Arc<dyn CredentialStore>,
        http: reqwest::Client,
    ) -> Self {
        Self {
            account_id: account_id.into(),
            auth_kind,
            store,
            http,
            auth_base_url: DEFAULT_ATLASSIAN_AUTH_BASE.to_string(),
            refresh_mutex: Arc::new(Mutex::new(())),
        }
    }

    pub fn with_auth_base_url(mut self, auth_base_url: impl Into<String>) -> Self {
        self.auth_base_url = auth_base_url.into();
        self
    }

    pub fn account_id(&self) -> &str {
        &self.account_id
    }

    pub fn auth_kind(&self) -> AuthKind {
        self.auth_kind
    }

    /// Returns a ready-to-send HTTP `Authorization` header value.
    /// When `force_refresh` is true or the OAuth token expires within 90s, performs a
    /// single-flight refresh and atomically persists the rotating refresh token before unlocking.
    pub async fn get_authorization_header(
        &self,
        force_refresh: bool,
    ) -> Result<String, JirushError> {
        let secret = self
            .store
            .get_secret(&self.account_id)?
            .ok_or(JirushError::AuthRequired)?;

        match secret {
            SecretBundle::ApiToken(ref bundle) => {
                let encoded = STANDARD.encode(format!("{}:{}", bundle.email, bundle.api_token));
                Ok(format!("Basic {encoded}"))
            }
            SecretBundle::OAuth(tokens) => {
                let needs_refresh =
                    force_refresh || tokens.expires_at <= Utc::now() + Duration::seconds(90);
                if !needs_refresh {
                    return Ok(format!("Bearer {}", tokens.access_token));
                }

                let previous_token = tokens.access_token.clone();
                let _guard = self.refresh_mutex.lock().await;

                // Re-read from store after acquiring lock; a concurrent caller may have just rotated it.
                let latest = match self.store.get_secret(&self.account_id)? {
                    Some(SecretBundle::OAuth(t)) => t,
                    _ => return Err(JirushError::AuthRequired),
                };

                let still_stale = latest.expires_at <= Utc::now() + Duration::seconds(90)
                    || (force_refresh && latest.access_token == previous_token);

                if !still_stale {
                    return Ok(format!("Bearer {}", latest.access_token));
                }

                let rotated: OAuthTokens =
                    refresh_access_token(&self.http, &self.auth_base_url, &latest).await?;
                self.store
                    .set_secret(&self.account_id, &SecretBundle::OAuth(rotated.clone()))?;

                Ok(format!("Bearer {}", rotated.access_token))
            }
            SecretBundle::AppOAuthSecret(_) => Err(JirushError::AuthRequired),
        }
    }
}
