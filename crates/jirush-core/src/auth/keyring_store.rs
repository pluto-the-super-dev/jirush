use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::JirushError;

const KEYRING_SERVICE: &str = "dev.jirush.desktop";
pub const OAUTH_APP_SECRET_KEY: &str = "__jirush_oauth_app_secret__";
const CHUNK_PREFIX: &str = "__JIRUSH_CHUNKED_V1__:";
// Windows Credential Manager limits each password blob to 2560 UTF-16 bytes (1280 UTF-16 code units).
// Keeping each chunk <= 900 UTF-16 code units leaves generous headroom across all OS backends.
const MAX_CHUNK_UTF16_UNITS: usize = 900;

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    #[zeroize(skip)]
    pub expires_at: DateTime<Utc>,
    pub client_id: String,
    pub client_secret: String,
    #[serde(default)]
    #[zeroize(skip)]
    pub broker_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct ApiTokenSecret {
    pub email: String,
    pub api_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SecretBundle {
    OAuth(OAuthTokens),
    ApiToken(ApiTokenSecret),
    AppOAuthSecret(String),
}

/// Abstract credential store allowing real OS keychain and deterministic test mocks.
pub trait CredentialStore: Send + Sync {
    fn get_secret(&self, account_id: &str) -> Result<Option<SecretBundle>, JirushError>;
    fn set_secret(&self, account_id: &str, secret: &SecretBundle) -> Result<(), JirushError>;
    fn delete_secret(&self, account_id: &str) -> Result<(), JirushError>;
}

/// Low-level string key/value backend for `ChunkedStore`.
pub trait RawKeyStore: Send + Sync {
    fn get_raw(&self, key: &str) -> Result<Option<String>, JirushError>;
    fn set_raw(&self, key: &str, value: &str) -> Result<(), JirushError>;
    fn delete_raw(&self, key: &str) -> Result<(), JirushError>;
}

#[derive(Debug, Default, Clone)]
pub struct OsKeyringBackend;

impl OsKeyringBackend {
    fn entry(&self, key: &str) -> Result<keyring::Entry, JirushError> {
        keyring::Entry::new(KEYRING_SERVICE, key).map_err(|e| JirushError::Keyring(e.to_string()))
    }
}

impl RawKeyStore for OsKeyringBackend {
    fn get_raw(&self, key: &str) -> Result<Option<String>, JirushError> {
        let entry = self.entry(key)?;
        match entry.get_password() {
            Ok(raw) => Ok(Some(raw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(JirushError::Keyring(e.to_string())),
        }
    }

    fn set_raw(&self, key: &str, value: &str) -> Result<(), JirushError> {
        let entry = self.entry(key)?;
        entry
            .set_password(value)
            .map_err(|e| JirushError::Keyring(e.to_string()))
    }

    fn delete_raw(&self, key: &str) -> Result<(), JirushError> {
        let entry = self.entry(key)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(JirushError::Keyring(e.to_string())),
        }
    }
}

/// Transparently chunks large JSON secrets across multiple keyring entries so long Atlassian
/// OAuth JWTs never exceed Windows Credential Manager's 2560-byte UTF-16 limit.
#[derive(Debug, Clone)]
pub struct ChunkedStore<B: RawKeyStore> {
    backend: B,
}

impl<B: RawKeyStore> ChunkedStore<B> {
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    fn chunk_key(account_id: &str, idx: usize) -> String {
        format!("{account_id}::chunk::{idx}")
    }

    fn parse_chunk_count(raw: &str) -> Option<usize> {
        raw.strip_prefix(CHUNK_PREFIX)?.trim().parse::<usize>().ok()
    }

    fn previous_chunk_count(&self, account_id: &str) -> Result<usize, JirushError> {
        match self.backend.get_raw(account_id)? {
            Some(raw) => Ok(Self::parse_chunk_count(&raw).unwrap_or(0)),
            None => Ok(0),
        }
    }

    fn split_utf16_chunks(input: &str, max_units: usize) -> Vec<String> {
        let mut chunks = Vec::new();
        let mut current = String::new();
        let mut current_units = 0usize;

        for ch in input.chars() {
            let units = ch.len_utf16();
            if current_units + units > max_units && !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
                current_units = 0;
            }
            current.push(ch);
            current_units += units;
        }
        if !current.is_empty() {
            chunks.push(current);
        }
        chunks
    }
}

impl<B: RawKeyStore> CredentialStore for ChunkedStore<B> {
    fn get_secret(&self, account_id: &str) -> Result<Option<SecretBundle>, JirushError> {
        let Some(mut raw) = self.backend.get_raw(account_id)? else {
            return Ok(None);
        };

        if let Some(count) = Self::parse_chunk_count(&raw) {
            raw.zeroize();
            let mut assembled = String::new();
            for idx in 0..count {
                let ckey = Self::chunk_key(account_id, idx);
                let Some(mut part) = self.backend.get_raw(&ckey)? else {
                    assembled.zeroize();
                    return Err(JirushError::Keyring(format!(
                        "Missing credential chunk {idx}/{count} for {account_id}"
                    )));
                };
                assembled.push_str(&part);
                part.zeroize();
            }
            let parsed = serde_json::from_str::<SecretBundle>(&assembled);
            assembled.zeroize();
            Ok(Some(parsed?))
        } else {
            let parsed = serde_json::from_str::<SecretBundle>(&raw);
            raw.zeroize();
            Ok(Some(parsed?))
        }
    }

    fn set_secret(&self, account_id: &str, secret: &SecretBundle) -> Result<(), JirushError> {
        let old_count = self.previous_chunk_count(account_id).unwrap_or(0);
        let mut raw = serde_json::to_string(secret)?;
        let utf16_len = raw.encode_utf16().count();

        if utf16_len <= MAX_CHUNK_UTF16_UNITS {
            let res = self.backend.set_raw(account_id, &raw);
            raw.zeroize();
            res?;
            for idx in 0..old_count {
                let _ = self.backend.delete_raw(&Self::chunk_key(account_id, idx));
            }
            return Ok(());
        }

        let mut chunks = Self::split_utf16_chunks(&raw, MAX_CHUNK_UTF16_UNITS);
        raw.zeroize();
        let new_count = chunks.len();

        for (idx, chunk) in chunks.iter().enumerate() {
            let ckey = Self::chunk_key(account_id, idx);
            if let Err(err) = self.backend.set_raw(&ckey, chunk) {
                for c in &mut chunks {
                    c.zeroize();
                }
                return Err(err);
            }
        }
        for c in &mut chunks {
            c.zeroize();
        }

        let manifest = format!("{CHUNK_PREFIX}{new_count}");
        self.backend.set_raw(account_id, &manifest)?;

        for idx in new_count..old_count {
            let _ = self.backend.delete_raw(&Self::chunk_key(account_id, idx));
        }

        Ok(())
    }

    fn delete_secret(&self, account_id: &str) -> Result<(), JirushError> {
        let old_count = self.previous_chunk_count(account_id).unwrap_or(0);
        for idx in 0..old_count {
            self.backend.delete_raw(&Self::chunk_key(account_id, idx))?;
        }
        self.backend.delete_raw(account_id)
    }
}

/// Native OS credential store backed by Windows Credential Manager, macOS Keychain,
/// or Linux Secret Service (GNOME Keyring / KWallet).
#[derive(Debug, Default, Clone)]
pub struct OsKeyringStore {
    inner: ChunkedStore<OsKeyringBackend>,
}

impl Default for ChunkedStore<OsKeyringBackend> {
    fn default() -> Self {
        Self::new(OsKeyringBackend)
    }
}

impl OsKeyringStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CredentialStore for OsKeyringStore {
    fn get_secret(&self, account_id: &str) -> Result<Option<SecretBundle>, JirushError> {
        self.inner.get_secret(account_id)
    }

    fn set_secret(&self, account_id: &str, secret: &SecretBundle) -> Result<(), JirushError> {
        self.inner.set_secret(account_id, secret)
    }

    fn delete_secret(&self, account_id: &str) -> Result<(), JirushError> {
        self.inner.delete_secret(account_id)
    }
}

/// Thread-safe in-memory store for automated tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryStore {
    inner: Arc<Mutex<HashMap<String, SecretBundle>>>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CredentialStore for InMemoryStore {
    fn get_secret(&self, account_id: &str) -> Result<Option<SecretBundle>, JirushError> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| JirushError::Keyring("InMemoryStore poisoned".into()))?;
        Ok(guard.get(account_id).cloned())
    }

    fn set_secret(&self, account_id: &str, secret: &SecretBundle) -> Result<(), JirushError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| JirushError::Keyring("InMemoryStore poisoned".into()))?;
        guard.insert(account_id.to_string(), secret.clone());
        Ok(())
    }

    fn delete_secret(&self, account_id: &str) -> Result<(), JirushError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| JirushError::Keyring("InMemoryStore poisoned".into()))?;
        guard.remove(account_id);
        Ok(())
    }
}

pub fn save_oauth_app_secret(store: &dyn CredentialStore, secret: &str) -> Result<(), JirushError> {
    if secret.trim().is_empty() {
        return Ok(());
    }
    store.set_secret(
        OAUTH_APP_SECRET_KEY,
        &SecretBundle::AppOAuthSecret(secret.trim().to_string()),
    )
}

pub fn load_oauth_app_secret(store: &dyn CredentialStore) -> Option<String> {
    match store.get_secret(OAUTH_APP_SECRET_KEY).ok().flatten()? {
        SecretBundle::AppOAuthSecret(s) if !s.trim().is_empty() => Some(s),
        _ => None,
    }
}
