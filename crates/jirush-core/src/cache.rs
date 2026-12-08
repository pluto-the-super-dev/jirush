use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::ProjectDirs;
use redb::{Database, ReadableTable, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};

use crate::error::JirushError;
use crate::models::{Board, BoardConfig, Issue, Project};

const PROJECTS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("projects");
const BOARDS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("boards");
const BOARD_CONFIGS_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("board_configs");
const ISSUES_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("issues");
const QUERIES_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("queries");

/// Pure-Rust persistent local cache backed by `redb`.
/// Enables instant stale-while-revalidate startup with zero C/SQLite dependencies.
#[derive(Clone)]
pub struct LocalCache {
    db: Arc<Database>,
}

impl LocalCache {
    pub fn default_cache_path() -> Result<PathBuf, JirushError> {
        let dirs = ProjectDirs::from("dev", "jirush", "Jirush")
            .ok_or_else(|| JirushError::Cache("Unable to resolve OS cache directory".into()))?;
        Ok(dirs.cache_dir().join("jirush-cache.redb"))
    }

    pub fn open_default() -> Result<Self, JirushError> {
        let path = Self::default_cache_path()?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self, JirushError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let db = Database::create(path).map_err(|e| JirushError::Cache(e.to_string()))?;
        let cache = Self { db: Arc::new(db) };
        cache.init_tables()?;
        Ok(cache)
    }

    fn init_tables(&self) -> Result<(), JirushError> {
        let write_txn = self
            .db
            .begin_write()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        {
            let _ = write_txn.open_table(PROJECTS_TABLE);
            let _ = write_txn.open_table(BOARDS_TABLE);
            let _ = write_txn.open_table(BOARD_CONFIGS_TABLE);
            let _ = write_txn.open_table(ISSUES_TABLE);
            let _ = write_txn.open_table(QUERIES_TABLE);
        }
        write_txn
            .commit()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        Ok(())
    }

    fn put_json<T: Serialize>(
        &self,
        table_def: TableDefinition<&str, &[u8]>,
        key: &str,
        value: &T,
    ) -> Result<(), JirushError> {
        let bytes = serde_json::to_vec(value)?;
        let write_txn = self
            .db
            .begin_write()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        {
            let mut table = write_txn
                .open_table(table_def)
                .map_err(|e| JirushError::Cache(e.to_string()))?;
            table
                .insert(key, bytes.as_slice())
                .map_err(|e| JirushError::Cache(e.to_string()))?;
        }
        write_txn
            .commit()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        Ok(())
    }

    fn get_json<T: DeserializeOwned>(
        &self,
        table_def: TableDefinition<&str, &[u8]>,
        key: &str,
    ) -> Result<Option<T>, JirushError> {
        let read_txn = self
            .db
            .begin_read()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        let table = read_txn
            .open_table(table_def)
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        match table
            .get(key)
            .map_err(|e| JirushError::Cache(e.to_string()))?
        {
            Some(guard) => {
                let parsed = serde_json::from_slice(guard.value())?;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    pub fn save_projects(&self, ns: &str, projects: &[Project]) -> Result<(), JirushError> {
        self.put_json(PROJECTS_TABLE, ns, &projects)
    }

    pub fn load_projects(&self, ns: &str) -> Result<Option<Vec<Project>>, JirushError> {
        self.get_json(PROJECTS_TABLE, ns)
    }

    pub fn save_boards(
        &self,
        ns: &str,
        project_key: &str,
        boards: &[Board],
    ) -> Result<(), JirushError> {
        let key = format!("{ns}:proj:{project_key}");
        self.put_json(BOARDS_TABLE, &key, &boards)
    }

    pub fn load_boards(
        &self,
        ns: &str,
        project_key: &str,
    ) -> Result<Option<Vec<Board>>, JirushError> {
        let key = format!("{ns}:proj:{project_key}");
        self.get_json(BOARDS_TABLE, &key)
    }

    pub fn save_board_config(
        &self,
        ns: &str,
        board_id: u64,
        cfg: &BoardConfig,
    ) -> Result<(), JirushError> {
        let key = format!("{ns}:board:{board_id}");
        self.put_json(BOARD_CONFIGS_TABLE, &key, cfg)
    }

    pub fn load_board_config(
        &self,
        ns: &str,
        board_id: u64,
    ) -> Result<Option<BoardConfig>, JirushError> {
        let key = format!("{ns}:board:{board_id}");
        self.get_json(BOARD_CONFIGS_TABLE, &key)
    }

    pub fn save_issue(&self, ns: &str, issue: &Issue) -> Result<(), JirushError> {
        let key = format!("{ns}:issue:{}", issue.key);
        self.put_json(ISSUES_TABLE, &key, issue)
    }

    pub fn save_issues(&self, ns: &str, issues: &[Issue]) -> Result<(), JirushError> {
        let write_txn = self
            .db
            .begin_write()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        {
            let mut table = write_txn
                .open_table(ISSUES_TABLE)
                .map_err(|e| JirushError::Cache(e.to_string()))?;
            for issue in issues {
                let key = format!("{ns}:issue:{}", issue.key);
                let bytes = serde_json::to_vec(issue)?;
                table
                    .insert(key.as_str(), bytes.as_slice())
                    .map_err(|e| JirushError::Cache(e.to_string()))?;
            }
        }
        write_txn
            .commit()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        Ok(())
    }

    pub fn load_issue(&self, ns: &str, issue_key: &str) -> Result<Option<Issue>, JirushError> {
        let key = format!("{ns}:issue:{issue_key}");
        self.get_json(ISSUES_TABLE, &key)
    }

    pub fn save_query_issues(
        &self,
        ns: &str,
        query_name: &str,
        issues: &[Issue],
    ) -> Result<(), JirushError> {
        self.save_issues(ns, issues)?;
        let keys: Vec<&str> = issues.iter().map(|i| i.key.as_str()).collect();
        let qkey = format!("{ns}:q:{query_name}");
        self.put_json(QUERIES_TABLE, &qkey, &keys)
    }

    pub fn load_query_issues(
        &self,
        ns: &str,
        query_name: &str,
    ) -> Result<Option<Vec<Issue>>, JirushError> {
        let qkey = format!("{ns}:q:{query_name}");
        let Some(keys): Option<Vec<String>> = self.get_json(QUERIES_TABLE, &qkey)? else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(keys.len());
        for k in keys {
            if let Some(issue) = self.load_issue(ns, &k)? {
                out.push(issue);
            }
        }
        Ok(Some(out))
    }

    pub fn clear_namespace(&self, ns: &str) -> Result<(), JirushError> {
        let prefix = format!("{ns}:");
        let write_txn = self
            .db
            .begin_write()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        for table_def in [
            PROJECTS_TABLE,
            BOARDS_TABLE,
            BOARD_CONFIGS_TABLE,
            ISSUES_TABLE,
            QUERIES_TABLE,
        ] {
            let mut table = write_txn
                .open_table(table_def)
                .map_err(|e| JirushError::Cache(e.to_string()))?;
            let matching_keys: Vec<String> = table
                .iter()
                .map_err(|e| JirushError::Cache(e.to_string()))?
                .filter_map(|entry| {
                    let (k, _) = entry.ok()?;
                    let key_str = k.value();
                    if key_str == ns || key_str.starts_with(&prefix) {
                        Some(key_str.to_string())
                    } else {
                        None
                    }
                })
                .collect();
            for k in matching_keys {
                let _ = table.remove(k.as_str());
            }
        }
        write_txn
            .commit()
            .map_err(|e| JirushError::Cache(e.to_string()))?;
        Ok(())
    }
}
