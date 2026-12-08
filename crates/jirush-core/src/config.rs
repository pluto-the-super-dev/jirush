use std::collections::HashMap;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::JirushError;
use crate::models::AccountProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreference {
    #[default]
    Light,
    Dark,
}

/// Non-secret user and workspace preferences stored in OS config directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub accounts: Vec<AccountProfile>,
    pub active_account_id: Option<String>,
    pub theme: ThemePreference,
    #[serde(default)]
    pub auth_broker_url: String,
    #[serde(default)]
    pub oauth_client_id: String,
    #[serde(default = "default_oauth_port")]
    pub oauth_port: u16,
    pub last_project_key: Option<String>,
}

fn default_oauth_port() -> u16 {
    41820
}

impl Default for AppConfig {
    fn default() -> Self {
        let dotenv = load_dotenv_map();
        Self {
            accounts: Vec::new(),
            active_account_id: None,
            theme: ThemePreference::Light,
            auth_broker_url: resolve_config_value(
                "JIRUSH_AUTH_BROKER_URL",
                &dotenv,
                option_env!("JIRUSH_AUTH_BROKER_URL"),
            ),
            oauth_client_id: resolve_config_value(
                "JIRUSH_OAUTH_CLIENT_ID",
                &dotenv,
                option_env!("JIRUSH_OAUTH_CLIENT_ID"),
            ),
            oauth_port: 41820,
            last_project_key: None,
        }
    }
}

/// Parses `.env` text cleanly without `unsafe` environment mutation.
pub fn parse_dotenv_str(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let Some((k, v)) = cleaned.split_once('=') else {
            continue;
        };
        let key = k.trim().to_string();
        if key.is_empty() {
            continue;
        }
        let mut val = v.trim().to_string();
        if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
            || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
        {
            val = val[1..val.len() - 1].to_string();
        }
        map.insert(key, val);
    }
    map
}

fn load_dotenv_map() -> HashMap<String, String> {
    let mut merged = HashMap::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let exe_env = dir.join(".env");
        if exe_env.exists()
            && let Ok(raw) = std::fs::read_to_string(exe_env)
        {
            merged.extend(parse_dotenv_str(&raw));
        }
    }
    let cwd_env = Path::new(".env");
    if cwd_env.exists()
        && let Ok(raw) = std::fs::read_to_string(cwd_env)
    {
        merged.extend(parse_dotenv_str(&raw));
    }
    merged
}

fn resolve_config_value(
    key: &str,
    dotenv: &HashMap<String, String>,
    compile_time: Option<&str>,
) -> String {
    std::env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| dotenv.get(key).filter(|s| !s.trim().is_empty()).cloned())
        .or_else(|| {
            compile_time
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
        })
        .unwrap_or_default()
}

pub fn resolve_oauth_client_secret() -> String {
    let dotenv = load_dotenv_map();
    resolve_config_value(
        "JIRUSH_OAUTH_CLIENT_SECRET",
        &dotenv,
        option_env!("JIRUSH_OAUTH_CLIENT_SECRET"),
    )
}

impl AppConfig {
    pub fn default_config_path() -> Result<PathBuf, JirushError> {
        let dirs = ProjectDirs::from("dev", "jirush", "Jirush")
            .ok_or_else(|| JirushError::Cache("Unable to resolve OS config directory".into()))?;
        Ok(dirs.config_dir().join("config.json"))
    }

    pub fn load_default() -> Result<Self, JirushError> {
        let path = Self::default_config_path()?;
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Result<Self, JirushError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        let mut cfg: Self = serde_json::from_str(&raw)?;
        let dotenv = load_dotenv_map();
        if cfg.auth_broker_url.trim().is_empty() {
            cfg.auth_broker_url = resolve_config_value(
                "JIRUSH_AUTH_BROKER_URL",
                &dotenv,
                option_env!("JIRUSH_AUTH_BROKER_URL"),
            );
        }
        if cfg.oauth_client_id.trim().is_empty() {
            cfg.oauth_client_id = resolve_config_value(
                "JIRUSH_OAUTH_CLIENT_ID",
                &dotenv,
                option_env!("JIRUSH_OAUTH_CLIENT_ID"),
            );
        }
        Ok(cfg)
    }

    pub fn save_default(&self) -> Result<(), JirushError> {
        let path = Self::default_config_path()?;
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), JirushError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(path, raw)?;
        Ok(())
    }

    pub fn active_account(&self) -> Option<&AccountProfile> {
        if let Some(active_id) = &self.active_account_id
            && let Some(acc) = self.accounts.iter().find(|a| &a.id == active_id)
        {
            return Some(acc);
        }
        self.accounts.first()
    }

    pub fn active_account_mut(&mut self) -> Option<&mut AccountProfile> {
        if let Some(active_id) = self.active_account_id.clone()
            && let Some(idx) = self.accounts.iter().position(|a| a.id == active_id)
        {
            return self.accounts.get_mut(idx);
        }
        self.accounts.first_mut()
    }

    pub fn upsert_account(&mut self, profile: AccountProfile) {
        let id = profile.id.clone();
        if let Some(existing) = self.accounts.iter_mut().find(|a| a.id == id) {
            *existing = profile;
        } else {
            self.accounts.push(profile);
        }
        self.active_account_id = Some(id);
    }

    pub fn remove_account(&mut self, account_id: &str) {
        self.accounts.retain(|a| a.id != account_id);
        if self.active_account_id.as_deref() == Some(account_id) {
            self.active_account_id = self.accounts.first().map(|a| a.id.clone());
        }
    }
}
