use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::adf::AdfDocument;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthKind {
    OAuth2,
    ApiToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JiraSite {
    pub cloud_id: Option<String>,
    pub name: String,
    pub url: String,
    pub avatar_url: Option<String>,
}

impl JiraSite {
    /// Stable cache key representing this site.
    pub fn cache_key(&self) -> String {
        self.cloud_id
            .clone()
            .unwrap_or_else(|| self.url.trim_end_matches('/').to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountProfile {
    pub id: String,
    pub display_name: String,
    pub email: String,
    pub account_id: Option<String>,
    pub auth_kind: AuthKind,
    pub sites: Vec<JiraSite>,
    pub active_site_index: usize,
}

impl AccountProfile {
    pub fn active_site(&self) -> Option<&JiraSite> {
        self.sites
            .get(self.active_site_index)
            .or_else(|| self.sites.first())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub key: String,
    pub name: String,
    pub project_type_key: String,
    pub style: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub id: u64,
    pub name: String,
    pub board_type: String,
    pub project_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardColumn {
    pub name: String,
    pub status_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardConfig {
    pub board_id: u64,
    pub columns: Vec<BoardColumn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sprint {
    pub id: u64,
    pub name: String,
    pub state: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub goal: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatusCategory {
    ToDo,
    InProgress,
    Done,
    Unknown,
}

impl StatusCategory {
    pub fn from_jira_key(key: &str) -> Self {
        match key {
            "new" | "to-do" | "todo" => Self::ToDo,
            "indeterminate" | "in-progress" => Self::InProgress,
            "done" => Self::Done,
            _ => Self::Unknown,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ToDo => "TO DO",
            Self::InProgress => "IN PROGRESS",
            Self::Done => "DONE",
            Self::Unknown => "OTHER",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueStatus {
    pub id: String,
    pub name: String,
    pub category: StatusCategory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Priority {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueType {
    pub id: String,
    pub name: String,
    pub subtask: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JiraUser {
    pub account_id: String,
    pub display_name: String,
    pub email_address: Option<String>,
    pub avatar_url: Option<String>,
}

impl JiraUser {
    pub fn initials(&self) -> String {
        let mut chars = self
            .display_name
            .split_whitespace()
            .filter_map(|part| part.chars().next())
            .take(2)
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>();
        if chars.is_empty() {
            chars.push('?');
        }
        chars
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub id: String,
    pub key: String,
    pub summary: String,
    pub description: Option<AdfDocument>,
    pub status: IssueStatus,
    pub priority: Option<Priority>,
    pub issue_type: IssueType,
    pub assignee: Option<JiraUser>,
    pub reporter: Option<JiraUser>,
    pub labels: Vec<String>,
    pub created: Option<DateTime<Utc>>,
    pub updated: Option<DateTime<Utc>>,
    pub project_key: Option<String>,
    pub parent_key: Option<String>,
    pub parent_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub id: String,
    pub name: String,
    pub to: IssueStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub author: JiraUser,
    pub body: AdfDocument,
    pub created: Option<DateTime<Utc>>,
    pub updated: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchPage {
    pub issues: Vec<Issue>,
    pub next_page_token: Option<String>,
    pub is_last: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateIssueRequest {
    pub project_key: String,
    pub issue_type_id: String,
    pub summary: String,
    pub description: Option<AdfDocument>,
    pub priority_id: Option<String>,
    pub assignee_account_id: Option<String>,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateIssueRequest {
    pub summary: Option<String>,
    pub description: Option<AdfDocument>,
    pub priority_id: Option<String>,
    /// `Some(Some(id))` assigns, `Some(None)` unassigns, `None` leaves untouched.
    pub assignee_account_id: Option<Option<String>>,
    pub labels: Option<Vec<String>>,
}

/// Helper for deserializing Jira REST API v3 Issue JSON payload flexibly.
pub fn parse_jira_issue(value: &Value) -> Option<Issue> {
    let id = value.get("id")?.as_str()?.to_string();
    let key = value.get("key")?.as_str()?.to_string();
    let fields = value.get("fields")?;

    let summary = fields
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("(No summary)")
        .to_string();

    let description = fields
        .get("description")
        .filter(|v| !v.is_null())
        .map(AdfDocument::from_json);

    let status_val = fields.get("status").unwrap_or(&Value::Null);
    let status = parse_status(status_val);

    let priority = fields
        .get("priority")
        .filter(|v| !v.is_null())
        .map(|p| Priority {
            id: p
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            name: p
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Medium")
                .to_string(),
            icon_url: p
                .get("iconUrl")
                .and_then(Value::as_str)
                .map(ToString::to_string),
        });

    let type_val = fields.get("issuetype").unwrap_or(&Value::Null);
    let issue_type = IssueType {
        id: type_val
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        name: type_val
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Task")
            .to_string(),
        subtask: type_val
            .get("subtask")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };

    let assignee = fields
        .get("assignee")
        .filter(|v| !v.is_null())
        .and_then(parse_user);
    let reporter = fields
        .get("reporter")
        .filter(|v| !v.is_null())
        .and_then(parse_user);

    let labels = fields
        .get("labels")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let created = fields
        .get("created")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let updated = fields
        .get("updated")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    let project_key = fields
        .get("project")
        .and_then(|p| p.get("key"))
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .or_else(|| key.split('-').next().map(ToString::to_string));

    let parent_key = fields
        .get("parent")
        .and_then(|p| p.get("key"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let parent_summary = fields
        .get("parent")
        .and_then(|p| p.get("fields"))
        .and_then(|pf| pf.get("summary"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(Issue {
        id,
        key,
        summary,
        description,
        status,
        priority,
        issue_type,
        assignee,
        reporter,
        labels,
        created,
        updated,
        project_key,
        parent_key,
        parent_summary,
    })
}

pub fn parse_status(status_val: &Value) -> IssueStatus {
    let cat_key = status_val
        .get("statusCategory")
        .and_then(|c| c.get("key"))
        .and_then(Value::as_str)
        .unwrap_or("");
    IssueStatus {
        id: status_val
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        name: status_val
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("To Do")
            .to_string(),
        category: StatusCategory::from_jira_key(cat_key),
    }
}

pub fn parse_user(val: &Value) -> Option<JiraUser> {
    let account_id = val
        .get("accountId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let display_name = val
        .get("displayName")
        .and_then(Value::as_str)
        .unwrap_or("Unknown User")
        .to_string();
    let email_address = val
        .get("emailAddress")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let avatar_url = val
        .get("avatarUrls")
        .and_then(|a| a.get("48x48").or_else(|| a.get("24x24")))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(JiraUser {
        account_id,
        display_name,
        email_address,
        avatar_url,
    })
}

pub fn parse_comment(val: &Value) -> Option<Comment> {
    let id = val.get("id")?.as_str()?.to_string();
    let author = val
        .get("author")
        .and_then(parse_user)
        .unwrap_or_else(|| JiraUser {
            account_id: String::new(),
            display_name: "Unknown".to_string(),
            email_address: None,
            avatar_url: None,
        });
    let body = val
        .get("body")
        .map(AdfDocument::from_json)
        .unwrap_or_default();
    let created = val
        .get("created")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let updated = val
        .get("updated")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));

    Some(Comment {
        id,
        author,
        body,
        created,
        updated,
    })
}
