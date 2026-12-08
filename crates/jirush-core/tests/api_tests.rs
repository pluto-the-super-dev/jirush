use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{Duration, Utc};
use jirush_core::adf::markdown_to_adf;
use jirush_core::api::JiraClient;
use jirush_core::auth::AuthManager;
use jirush_core::auth::keyring_store::{
    ApiTokenSecret, CredentialStore, InMemoryStore, OAuthTokens, SecretBundle,
};
use jirush_core::models::{AuthKind, CreateIssueRequest, JiraSite, UpdateIssueRequest};
use serde_json::{Value, json};
use wiremock::matchers::{body_json_schema, header, method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

fn sample_issue_json(key: &str, summary: &str, status_name: &str, cat_key: &str) -> Value {
    json!({
        "id": "10001",
        "key": key,
        "fields": {
            "summary": summary,
            "description": {
                "version": 1,
                "type": "doc",
                "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Body" }] }]
            },
            "status": {
                "id": "3",
                "name": status_name,
                "statusCategory": { "key": cat_key }
            },
            "priority": { "id": "2", "name": "High" },
            "issuetype": { "id": "10002", "name": "Task", "subtask": false },
            "assignee": { "accountId": "acc-user", "displayName": "Adit" },
            "labels": ["rust", "desktop"],
            "project": { "key": "JR" }
        }
    })
}

#[test]
fn oauth_and_api_token_resolve_expected_base_urls() {
    let store = Arc::new(InMemoryStore::new());
    let http = reqwest::Client::new();
    let site = JiraSite {
        cloud_id: Some("cloud-999".to_string()),
        name: "Acme".to_string(),
        url: "https://acme.atlassian.net".to_string(),
        avatar_url: None,
    };

    let oauth_auth = Arc::new(AuthManager::new(
        "o1",
        AuthKind::OAuth2,
        store.clone(),
        http.clone(),
    ));
    let oauth_client = JiraClient::new(http.clone(), oauth_auth, site.clone());
    assert_eq!(
        oauth_client.resolved_base_url().unwrap(),
        "https://api.atlassian.com/ex/jira/cloud-999"
    );

    let tok_auth = Arc::new(AuthManager::new(
        "t1",
        AuthKind::ApiToken,
        store,
        http.clone(),
    ));
    let tok_client = JiraClient::new(http, tok_auth, site);
    assert_eq!(
        tok_client.resolved_base_url().unwrap(),
        "https://acme.atlassian.net"
    );
}

#[tokio::test]
async fn search_jql_uses_v3_endpoint_with_next_page_token_never_start_at() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/rest/api/3/search/jql"))
        .respond_with(|req: &Request| {
            let body: Value = serde_json::from_slice(&req.body).unwrap();
            assert!(
                body.get("startAt").is_none(),
                "legacy startAt must NEVER be sent"
            );
            if body.get("nextPageToken").and_then(Value::as_str) == Some("page-2") {
                ResponseTemplate::new(200).set_body_json(json!({
                    "issues": [sample_issue_json("JR-2", "Second page issue", "Done", "done")],
                    "isLast": true
                }))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({
                    "issues": [sample_issue_json("JR-1", "First page issue", "To Do", "new")],
                    "nextPageToken": "page-2",
                    "isLast": false
                }))
            }
        })
        .mount(&server)
        .await;

    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "acc",
            &SecretBundle::ApiToken(ApiTokenSecret {
                email: "dev@acme.com".into(),
                api_token: "secret".into(),
            }),
        )
        .unwrap();

    let auth = Arc::new(AuthManager::new(
        "acc",
        AuthKind::ApiToken,
        store,
        reqwest::Client::new(),
    ));
    let site = JiraSite {
        cloud_id: None,
        name: "Acme".into(),
        url: server.uri(),
        avatar_url: None,
    };
    let client = JiraClient::new(reqwest::Client::new(), auth, site);

    let p1 = client.search_jql("project = JR", None, 25).await.unwrap();
    assert_eq!(p1.issues.len(), 1);
    assert_eq!(p1.issues[0].key, "JR-1");
    assert_eq!(p1.next_page_token.as_deref(), Some("page-2"));
    assert!(!p1.is_last);

    let p2 = client
        .search_jql("project = JR", p1.next_page_token.as_deref(), 25)
        .await
        .unwrap();
    assert_eq!(p2.issues.len(), 1);
    assert_eq!(p2.issues[0].key, "JR-2");
    assert!(p2.is_last);
}

#[tokio::test]
async fn retries_on_429_and_401_force_refresh() {
    let server = MockServer::start().await;

    struct RateThenOk(AtomicUsize);
    impl Respond for RateThenOk {
        fn respond(&self, req: &Request) -> ResponseTemplate {
            let n = self.0.fetch_add(1, Ordering::SeqCst);
            let auth_hdr = req
                .headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if n == 0 {
                ResponseTemplate::new(401).set_body_string("expired")
            } else if n == 1 {
                assert_eq!(auth_hdr, "Bearer refreshed_tok");
                ResponseTemplate::new(429)
                    .insert_header("Retry-After", "0")
                    .set_body_string("slow down")
            } else {
                ResponseTemplate::new(200).set_body_json(json!({
                    "accountId": "u1",
                    "displayName": "Adit"
                }))
            }
        }
    }

    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "refreshed_tok",
            "refresh_token": "rot_2",
            "expires_in": 3600
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/rest/api/3/myself"))
        .respond_with(RateThenOk(AtomicUsize::new(0)))
        .expect(3)
        .mount(&server)
        .await;

    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "oauth-acc",
            &SecretBundle::OAuth(OAuthTokens {
                access_token: "old_tok".into(),
                refresh_token: "rot_1".into(),
                expires_at: Utc::now() + Duration::minutes(30),
                client_id: "cid".into(),
                client_secret: "csec".into(),
                broker_url: None,
            }),
        )
        .unwrap();

    let http = reqwest::Client::new();
    let auth = Arc::new(
        AuthManager::new("oauth-acc", AuthKind::OAuth2, store, http.clone())
            .with_auth_base_url(server.uri()),
    );
    let site = JiraSite {
        cloud_id: Some("cid".into()),
        name: "Acme".into(),
        url: "https://acme.atlassian.net".into(),
        avatar_url: None,
    };
    let client = JiraClient::new(http, auth, site).with_base_url_override(server.uri());

    let me = client.get_myself().await.unwrap();
    assert_eq!(me.display_name, "Adit");
}

#[tokio::test]
async fn crud_transitions_comments_and_agile_endpoints_work() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/rest/api/3/issue"))
        .and(header("accept", "application/json"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "10055",
            "key": "JR-55"
        })))
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/rest/api/3/issue/JR-55"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/rest/api/3/issue/JR-55/transitions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "transitions": [
                {
                    "id": "21",
                    "name": "In Progress",
                    "to": { "id": "3", "name": "In Progress", "statusCategory": { "key": "indeterminate" } }
                }
            ]
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/rest/api/3/issue/JR-55/transitions"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/rest/api/3/issue/JR-55/comment"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": "c1",
            "author": { "accountId": "u1", "displayName": "Adit" },
            "body": { "version": 1, "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Done!" }] }] }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/rest/agile/1.0/board"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "values": [{ "id": 7, "name": "JR Board", "type": "scrum", "location": { "projectKey": "JR" } }]
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/rest/agile/1.0/board/7/configuration"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "columnConfig": {
                "columns": [
                    { "name": "To Do", "statuses": [{ "id": "10000" }] },
                    { "name": "Done", "statuses": [{ "id": "10001" }] }
                ]
            }
        })))
        .mount(&server)
        .await;

    // Keep unused import check satisfied cleanly
    let _ = body_json_schema::<Value>;

    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "t",
            &SecretBundle::ApiToken(ApiTokenSecret {
                email: "a@b.com".into(),
                api_token: "tok".into(),
            }),
        )
        .unwrap();
    let auth = Arc::new(AuthManager::new(
        "t",
        AuthKind::ApiToken,
        store,
        reqwest::Client::new(),
    ));
    let client = JiraClient::new(
        reqwest::Client::new(),
        auth,
        JiraSite {
            cloud_id: None,
            name: "Local".into(),
            url: server.uri(),
            avatar_url: None,
        },
    );

    let key = client
        .create_issue(&CreateIssueRequest {
            project_key: "JR".into(),
            issue_type_id: "10002".into(),
            summary: "Build Rust client".into(),
            description: Some(markdown_to_adf("Initial description")),
            priority_id: None,
            assignee_account_id: None,
            labels: vec!["rust".into()],
        })
        .await
        .unwrap();
    assert_eq!(key, "JR-55");

    client
        .update_issue(
            "JR-55",
            &UpdateIssueRequest {
                summary: Some("Updated summary".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let transitions = client.get_transitions("JR-55").await.unwrap();
    assert_eq!(transitions[0].id, "21");
    client.transition_issue("JR-55", "21").await.unwrap();

    let comment = client
        .add_comment("JR-55", &markdown_to_adf("Done!"))
        .await
        .unwrap();
    assert_eq!(comment.id, "c1");

    let boards = client.list_boards("JR").await.unwrap();
    assert_eq!(boards[0].id, 7);
    let cfg = client.get_board_config(7).await.unwrap();
    assert_eq!(cfg.columns.len(), 2);
}
