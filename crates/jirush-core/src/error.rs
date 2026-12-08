use thiserror::Error;

/// Unified error type for all `jirush-core` operations.
#[derive(Debug, Error)]
pub enum JirushError {
    #[error("Authentication required. Please sign in to an Atlassian account.")]
    AuthRequired,

    #[error("OAuth login was cancelled.")]
    OAuthCancelled,

    #[error("OAuth login timed out waiting for browser callback.")]
    OAuthTimeout,

    #[error("OAuth state mismatch; possible CSRF attempt or stale callback.")]
    OAuthStateMismatch,

    #[error("OAuth token refresh failed: {0}")]
    TokenRefreshFailed(String),

    #[error("Credential store error: {0}")]
    Keyring(String),

    #[error("Jira API error (HTTP {status}): {message}")]
    ApiError {
        status: u16,
        message: String,
        error_messages: Vec<String>,
    },

    #[error("Rate limited by Jira API; retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("JSON serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Local cache error: {0}")]
    Cache(String),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl JirushError {
    /// Returns a concise, user-friendly message suitable for UI banners and toasts.
    pub fn user_message(&self) -> String {
        match self {
            Self::ApiError {
                status,
                message,
                error_messages,
            } => {
                if let Some(first) = error_messages.first() {
                    format!("Jira ({status}): {first}")
                } else {
                    format!("Jira ({status}): {message}")
                }
            }
            _ => self.to_string(),
        }
    }
}
