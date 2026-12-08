use reqwest::Method;
use serde_json::{Value, json};
use url::form_urlencoded;

use crate::adf::AdfDocument;
use crate::api::client::JiraClient;
use crate::error::JirushError;
use crate::models::{
    Board, BoardColumn, BoardConfig, Comment, CreateIssueRequest, Issue, IssueType, JiraUser,
    Priority, Project, SearchPage, Sprint, Transition, UpdateIssueRequest, parse_comment,
    parse_jira_issue, parse_status, parse_user,
};

const DEFAULT_ISSUE_FIELDS: &[&str] = &[
    "summary",
    "description",
    "status",
    "priority",
    "issuetype",
    "assignee",
    "reporter",
    "labels",
    "created",
    "updated",
    "project",
    "parent",
];

impl JiraClient {
    /// `GET /rest/api/3/myself`
    pub async fn get_myself(&self) -> Result<JiraUser, JirushError> {
        let val = self
            .request_json(Method::GET, "/rest/api/3/myself", None)
            .await?;
        parse_user(&val).ok_or_else(|| JirushError::ApiError {
            status: 200,
            message: "Unexpected /myself payload".into(),
            error_messages: Vec::new(),
        })
    }

    /// `GET /rest/api/3/project/search`
    pub async fn list_projects(&self) -> Result<Vec<Project>, JirushError> {
        let val = self
            .request_json(
                Method::GET,
                "/rest/api/3/project/search?maxResults=100&orderBy=name",
                None,
            )
            .await?;

        let values = val
            .get("values")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(values
            .into_iter()
            .filter_map(|p| {
                let id = p.get("id")?.as_str()?.to_string();
                let key = p.get("key")?.as_str()?.to_string();
                let name = p.get("name")?.as_str()?.to_string();
                let project_type_key = p
                    .get("projectTypeKey")
                    .and_then(Value::as_str)
                    .unwrap_or("software")
                    .to_string();
                let style = p
                    .get("style")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                let avatar_url = p
                    .get("avatarUrls")
                    .and_then(|a| a.get("48x48").or_else(|| a.get("24x24")))
                    .and_then(Value::as_str)
                    .map(ToString::to_string);

                Some(Project {
                    id,
                    key,
                    name,
                    project_type_key,
                    style,
                    avatar_url,
                })
            })
            .collect())
    }

    /// Enhanced Jira Cloud JQL search: `POST /rest/api/3/search/jql` using cursor `nextPageToken`.
    pub async fn search_jql(
        &self,
        jql: &str,
        next_page_token: Option<&str>,
        max_results: u32,
    ) -> Result<SearchPage, JirushError> {
        let mut payload = json!({
            "jql": jql,
            "maxResults": max_results.clamp(1, 100),
            "fields": DEFAULT_ISSUE_FIELDS,
        });
        if let Some(token) = next_page_token
            && !token.is_empty()
        {
            payload["nextPageToken"] = json!(token);
        }

        let val = self
            .request_json(Method::POST, "/rest/api/3/search/jql", Some(&payload))
            .await?;

        let issues = val
            .get("issues")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_jira_issue).collect())
            .unwrap_or_default();

        let next_token = val
            .get("nextPageToken")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let is_last = val
            .get("isLast")
            .and_then(Value::as_bool)
            .unwrap_or(next_token.is_none());

        Ok(SearchPage {
            issues,
            next_page_token: next_token,
            is_last,
        })
    }

    /// `GET /rest/api/3/issue/{key}`
    pub async fn get_issue(&self, issue_key: &str) -> Result<Issue, JirushError> {
        let path = format!(
            "/rest/api/3/issue/{}?fields={}",
            issue_key,
            DEFAULT_ISSUE_FIELDS.join(",")
        );
        let val = self.request_json(Method::GET, &path, None).await?;
        parse_jira_issue(&val).ok_or_else(|| JirushError::ApiError {
            status: 200,
            message: format!("Failed to parse issue {issue_key}"),
            error_messages: Vec::new(),
        })
    }

    /// `POST /rest/api/3/issue` -> returns created issue key.
    pub async fn create_issue(&self, req: &CreateIssueRequest) -> Result<String, JirushError> {
        let mut fields = json!({
            "project": { "key": req.project_key },
            "issuetype": { "id": req.issue_type_id },
            "summary": req.summary,
        });

        if let Some(desc) = &req.description
            && !desc.is_empty()
        {
            fields["description"] = desc.to_json();
        }
        if let Some(prio_id) = &req.priority_id
            && !prio_id.is_empty()
        {
            fields["priority"] = json!({ "id": prio_id });
        }
        if let Some(assignee) = &req.assignee_account_id
            && !assignee.is_empty()
        {
            fields["assignee"] = json!({ "accountId": assignee });
        }
        if !req.labels.is_empty() {
            fields["labels"] = json!(req.labels);
        }

        let payload = json!({ "fields": fields });
        let val = self
            .request_json(Method::POST, "/rest/api/3/issue", Some(&payload))
            .await?;

        val.get("key")
            .and_then(Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| JirushError::ApiError {
                status: 200,
                message: "Missing created issue key in response".into(),
                error_messages: Vec::new(),
            })
    }

    /// `PUT /rest/api/3/issue/{key}`
    pub async fn update_issue(
        &self,
        issue_key: &str,
        req: &UpdateIssueRequest,
    ) -> Result<(), JirushError> {
        let mut fields = serde_json::Map::new();
        if let Some(summary) = &req.summary {
            fields.insert("summary".into(), json!(summary));
        }
        if let Some(desc) = &req.description {
            fields.insert("description".into(), desc.to_json());
        }
        if let Some(prio_id) = &req.priority_id {
            fields.insert("priority".into(), json!({ "id": prio_id }));
        }
        if let Some(assignee_opt) = &req.assignee_account_id {
            match assignee_opt {
                Some(id) => {
                    fields.insert("assignee".into(), json!({ "accountId": id }));
                }
                None => {
                    fields.insert("assignee".into(), Value::Null);
                }
            }
        }
        if let Some(labels) = &req.labels {
            fields.insert("labels".into(), json!(labels));
        }

        let path = format!("/rest/api/3/issue/{issue_key}");
        let payload = json!({ "fields": Value::Object(fields) });
        let _ = self
            .request_json(Method::PUT, &path, Some(&payload))
            .await?;
        Ok(())
    }

    /// `GET /rest/api/3/issue/{key}/transitions`
    pub async fn get_transitions(&self, issue_key: &str) -> Result<Vec<Transition>, JirushError> {
        let path = format!("/rest/api/3/issue/{issue_key}/transitions");
        let val = self.request_json(Method::GET, &path, None).await?;
        let arr = val
            .get("transitions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(arr
            .into_iter()
            .filter_map(|t| {
                let id = t.get("id")?.as_str()?.to_string();
                let name = t.get("name")?.as_str()?.to_string();
                let to = parse_status(t.get("to")?);
                Some(Transition { id, name, to })
            })
            .collect())
    }

    /// `POST /rest/api/3/issue/{key}/transitions`
    pub async fn transition_issue(
        &self,
        issue_key: &str,
        transition_id: &str,
    ) -> Result<(), JirushError> {
        let path = format!("/rest/api/3/issue/{issue_key}/transitions");
        let payload = json!({ "transition": { "id": transition_id } });
        let _ = self
            .request_json(Method::POST, &path, Some(&payload))
            .await?;
        Ok(())
    }

    /// `GET /rest/api/3/issue/{key}/comment`
    pub async fn get_comments(&self, issue_key: &str) -> Result<Vec<Comment>, JirushError> {
        let path = format!("/rest/api/3/issue/{issue_key}/comment?orderBy=-created&maxResults=50");
        let val = self.request_json(Method::GET, &path, None).await?;
        let arr = val
            .get("comments")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(arr.iter().filter_map(parse_comment).collect())
    }

    /// `POST /rest/api/3/issue/{key}/comment`
    pub async fn add_comment(
        &self,
        issue_key: &str,
        body: &AdfDocument,
    ) -> Result<Comment, JirushError> {
        let path = format!("/rest/api/3/issue/{issue_key}/comment");
        let payload = json!({ "body": body.to_json() });
        let val = self
            .request_json(Method::POST, &path, Some(&payload))
            .await?;
        parse_comment(&val).ok_or_else(|| JirushError::ApiError {
            status: 200,
            message: "Unexpected comment creation response".into(),
            error_messages: Vec::new(),
        })
    }

    /// `GET /rest/api/3/issue/createmeta/{project}/issuetypes` with fallback to `/rest/api/3/project/{project}`
    pub async fn get_create_issue_types(
        &self,
        project_key: &str,
    ) -> Result<Vec<IssueType>, JirushError> {
        let meta_path = format!("/rest/api/3/issue/createmeta/{project_key}/issuetypes");
        match self.request_json(Method::GET, &meta_path, None).await {
            Ok(val) => {
                let arr = val
                    .get("issueTypes")
                    .or_else(|| val.get("values"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let parsed = parse_issue_types(arr);
                if !parsed.is_empty() {
                    return Ok(parsed);
                }
            }
            Err(JirushError::ApiError { status: 404, .. }) => {}
            Err(err) => return Err(err),
        }

        let proj_path = format!("/rest/api/3/project/{project_key}");
        let val = self.request_json(Method::GET, &proj_path, None).await?;
        let arr = val
            .get("issueTypes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(parse_issue_types(arr))
    }

    /// `GET /rest/api/3/priority`
    pub async fn list_priorities(&self) -> Result<Vec<Priority>, JirushError> {
        let val = self
            .request_json(Method::GET, "/rest/api/3/priority", None)
            .await?;
        let arr = val.as_array().cloned().unwrap_or_default();
        Ok(arr
            .into_iter()
            .filter_map(|p| {
                Some(Priority {
                    id: p.get("id")?.as_str()?.to_string(),
                    name: p.get("name")?.as_str()?.to_string(),
                    icon_url: p
                        .get("iconUrl")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                })
            })
            .collect())
    }

    /// `GET /rest/api/3/user/assignable/search`
    pub async fn search_assignable_users(
        &self,
        project_key: &str,
        query: &str,
    ) -> Result<Vec<JiraUser>, JirushError> {
        let encoded_query: String =
            form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
        let path = format!(
            "/rest/api/3/user/assignable/search?project={project_key}&query={encoded_query}&maxResults=25"
        );
        let val = self.request_json(Method::GET, &path, None).await?;
        let arr = val.as_array().cloned().unwrap_or_default();
        Ok(arr.iter().filter_map(parse_user).collect())
    }

    /// `GET /rest/agile/1.0/board?projectKeyOrId={key}`
    pub async fn list_boards(&self, project_key: &str) -> Result<Vec<Board>, JirushError> {
        let path = format!("/rest/agile/1.0/board?projectKeyOrId={project_key}&maxResults=50");
        let val = self.request_json(Method::GET, &path, None).await?;
        let arr = val
            .get("values")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        Ok(arr
            .into_iter()
            .filter_map(|b| {
                let id = b.get("id")?.as_u64()?;
                let name = b.get("name")?.as_str()?.to_string();
                let board_type = b
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("kanban")
                    .to_string();
                let p_key = b
                    .get("location")
                    .and_then(|l| l.get("projectKey"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
                    .or_else(|| Some(project_key.to_string()));
                Some(Board {
                    id,
                    name,
                    board_type,
                    project_key: p_key,
                })
            })
            .collect())
    }

    /// `GET /rest/agile/1.0/board/{board_id}/configuration`
    pub async fn get_board_config(&self, board_id: u64) -> Result<BoardConfig, JirushError> {
        let path = format!("/rest/agile/1.0/board/{board_id}/configuration");
        let val = self.request_json(Method::GET, &path, None).await?;
        let cols_arr = val
            .get("columnConfig")
            .and_then(|c| c.get("columns"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let columns = cols_arr
            .into_iter()
            .filter_map(|col| {
                let name = col.get("name")?.as_str()?.to_string();
                let status_ids = col
                    .get("statuses")
                    .and_then(Value::as_array)
                    .map(|statuses| {
                        statuses
                            .iter()
                            .filter_map(|s| s.get("id").and_then(Value::as_str))
                            .map(ToString::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                Some(BoardColumn { name, status_ids })
            })
            .collect();

        Ok(BoardConfig { board_id, columns })
    }

    /// `GET /rest/agile/1.0/board/{board_id}/sprint?state=active`
    pub async fn list_active_sprints(&self, board_id: u64) -> Result<Vec<Sprint>, JirushError> {
        let path = format!("/rest/agile/1.0/board/{board_id}/sprint?state=active");
        let val = self.request_json(Method::GET, &path, None).await?;
        let arr = val
            .get("values")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(arr
            .into_iter()
            .filter_map(|s| {
                Some(Sprint {
                    id: s.get("id")?.as_u64()?,
                    name: s.get("name")?.as_str()?.to_string(),
                    state: s
                        .get("state")
                        .and_then(Value::as_str)
                        .unwrap_or("active")
                        .to_string(),
                    start_date: s
                        .get("startDate")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    end_date: s
                        .get("endDate")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    goal: s
                        .get("goal")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                })
            })
            .collect())
    }

    /// `GET /rest/agile/1.0/board/{board_id}/issue`
    pub async fn get_board_issues(&self, board_id: u64) -> Result<Vec<Issue>, JirushError> {
        let path = format!(
            "/rest/agile/1.0/board/{board_id}/issue?maxResults=100&fields={}",
            DEFAULT_ISSUE_FIELDS.join(",")
        );
        let val = self.request_json(Method::GET, &path, None).await?;
        Ok(val
            .get("issues")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_jira_issue).collect())
            .unwrap_or_default())
    }

    /// `GET /rest/agile/1.0/sprint/{sprint_id}/issue`
    pub async fn get_sprint_issues(&self, sprint_id: u64) -> Result<Vec<Issue>, JirushError> {
        let path = format!(
            "/rest/agile/1.0/sprint/{sprint_id}/issue?maxResults=100&fields={}",
            DEFAULT_ISSUE_FIELDS.join(",")
        );
        let val = self.request_json(Method::GET, &path, None).await?;
        Ok(val
            .get("issues")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_jira_issue).collect())
            .unwrap_or_default())
    }
}

fn parse_issue_types(arr: Vec<Value>) -> Vec<IssueType> {
    arr.into_iter()
        .filter_map(|t| {
            let subtask = t.get("subtask").and_then(Value::as_bool).unwrap_or(false);
            Some(IssueType {
                id: t.get("id")?.as_str()?.to_string(),
                name: t.get("name")?.as_str()?.to_string(),
                subtask,
            })
        })
        .collect()
}
