use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{Duration, Utc};
use jirush_core::auth::AuthManager;
use jirush_core::auth::deeplink::{DeepLinkPayload, parse_deeplink_uri};
use jirush_core::auth::keyring_store::{
    ApiTokenSecret, ChunkedStore, CredentialStore, InMemoryStore, OAuthTokens, RawKeyStore,
    SecretBundle,
};
use jirush_core::config::parse_dotenv_str;
use jirush_core::error::JirushError;
use jirush_core::models::AuthKind;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn single_flight_rotating_refresh_token_runs_only_once_under_concurrency() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "fresh_access_token_xyz",
            "refresh_token": "rotated_refresh_token_2",
            "expires_in": 3600,
            "token_type": "Bearer"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "acc-1",
            &SecretBundle::OAuth(OAuthTokens {
                access_token: "expired_access_token".to_string(),
                refresh_token: "initial_refresh_token_1".to_string(),
                expires_at: Utc::now() - Duration::minutes(5),
                client_id: "cid".to_string(),
                client_secret: "csec".to_string(),
                broker_url: None,
            }),
        )
        .unwrap();

    let http = reqwest::Client::new();
    let auth = Arc::new(
        AuthManager::new("acc-1", AuthKind::OAuth2, store.clone(), http)
            .with_auth_base_url(server.uri()),
    );

    let mut handles = Vec::new();
    for _ in 0..10 {
        let auth_clone = auth.clone();
        handles.push(tokio::spawn(async move {
            auth_clone.get_authorization_header(false).await
        }));
    }

    for h in handles {
        let header = h.await.unwrap().unwrap();
        assert_eq!(header, "Bearer fresh_access_token_xyz");
    }

    match store.get_secret("acc-1").unwrap().unwrap() {
        SecretBundle::OAuth(tokens) => {
            assert_eq!(tokens.access_token, "fresh_access_token_xyz");
            assert_eq!(tokens.refresh_token, "rotated_refresh_token_2");
        }
        _ => panic!("expected OAuth secret bundle"),
    }
}

#[tokio::test]
async fn api_token_produces_basic_auth_header() {
    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "acc-basic",
            &SecretBundle::ApiToken(jirush_core::auth::keyring_store::ApiTokenSecret {
                email: "user@example.com".to_string(),
                api_token: "tok123".to_string(),
            }),
        )
        .unwrap();

    let auth = AuthManager::new(
        "acc-basic",
        AuthKind::ApiToken,
        store,
        reqwest::Client::new(),
    );
    let header = auth.get_authorization_header(false).await.unwrap();
    assert_eq!(header, "Basic dXNlckBleGFtcGxlLmNvbTp0b2sxMjM=");
}

#[test]
fn deeplink_uri_parses_broker_tokens_oauth_code_and_focus() {
    assert_eq!(
        parse_deeplink_uri("jirush://open").unwrap(),
        DeepLinkPayload::FocusOnly
    );

    let code = parse_deeplink_uri("jirush://auth/callback?code=abc123&state=st99").unwrap();
    assert_eq!(
        code,
        DeepLinkPayload::OAuthCode {
            state: "st99".into(),
            code: "abc123".into(),
        }
    );

    let payload = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&json!({
            "access_token": "tok_a",
            "refresh_token": "tok_r",
            "expires_in": 3600
        }))
        .unwrap(),
    );
    let broker = parse_deeplink_uri(&format!(
        "jirush://auth/callback?payload={payload}&state=st42"
    ))
    .unwrap();
    assert_eq!(
        broker,
        DeepLinkPayload::BrokerTokens {
            state: "st42".into(),
            access_token: "tok_a".into(),
            refresh_token: "tok_r".into(),
            expires_in: 3600,
        }
    );
}

#[tokio::test]
async fn broker_mode_rotates_refresh_token_via_broker_without_client_secret() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/refresh"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "broker_access_2",
            "refresh_token": "broker_refresh_2",
            "expires_in": 3600
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = Arc::new(InMemoryStore::new());
    store
        .set_secret(
            "broker-acc",
            &SecretBundle::OAuth(OAuthTokens {
                access_token: "old_access".into(),
                refresh_token: "broker_refresh_1".into(),
                expires_at: Utc::now() - Duration::minutes(1),
                client_id: String::new(),
                client_secret: String::new(),
                broker_url: Some(server.uri()),
            }),
        )
        .unwrap();

    let auth = AuthManager::new(
        "broker-acc",
        AuthKind::OAuth2,
        store.clone(),
        reqwest::Client::new(),
    );
    let hdr = auth.get_authorization_header(false).await.unwrap();
    assert_eq!(hdr, "Bearer broker_access_2");

    match store.get_secret("broker-acc").unwrap().unwrap() {
        SecretBundle::OAuth(t) => {
            assert_eq!(t.refresh_token, "broker_refresh_2");
            assert_eq!(t.broker_url.as_deref(), Some(server.uri().as_str()));
        }
        _ => panic!("expected OAuth secret"),
    }
}

#[test]
fn dotenv_parser_reads_key_values_and_ignores_comments() {
    let raw = r#"
# Comment line
JIRUSH_AUTH_BROKER_URL="https://auth.example.workers.dev"
export JIRUSH_OAUTH_CLIENT_ID='cid-123'
JIRUSH_OAUTH_CLIENT_SECRET=secret-xyz
"#;
    let parsed = parse_dotenv_str(raw);
    assert_eq!(
        parsed.get("JIRUSH_AUTH_BROKER_URL").map(String::as_str),
        Some("https://auth.example.workers.dev")
    );
    assert_eq!(
        parsed.get("JIRUSH_OAUTH_CLIENT_ID").map(String::as_str),
        Some("cid-123")
    );
    assert_eq!(
        parsed.get("JIRUSH_OAUTH_CLIENT_SECRET").map(String::as_str),
        Some("secret-xyz")
    );
}

#[derive(Default)]
struct WindowsLimitMockBackend {
    map: Mutex<HashMap<String, String>>,
}

impl RawKeyStore for WindowsLimitMockBackend {
    fn get_raw(&self, key: &str) -> Result<Option<String>, JirushError> {
        Ok(self.map.lock().unwrap().get(key).cloned())
    }

    fn set_raw(&self, key: &str, value: &str) -> Result<(), JirushError> {
        let utf16_bytes = value.encode_utf16().count() * 2;
        if utf16_bytes > 2560 {
            return Err(JirushError::Keyring(
                "Attribute 'password encoded as UTF-16' is longer than platform limit of 2560 chars"
                    .into(),
            ));
        }
        self.map
            .lock()
            .unwrap()
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete_raw(&self, key: &str) -> Result<(), JirushError> {
        self.map.lock().unwrap().remove(key);
        Ok(())
    }
}

#[test]
fn chunked_store_handles_large_atlassian_jwt_under_windows_2560_byte_limit() {
    let store = ChunkedStore::new(WindowsLimitMockBackend::default());
    let large_access = "eyJhbGciOiJSUzI1NiJ9.".to_string() + &"a".repeat(3200);
    let large_refresh = "rt_".to_string() + &"r".repeat(1200);

    let bundle = SecretBundle::OAuth(OAuthTokens {
        access_token: large_access.clone(),
        refresh_token: large_refresh.clone(),
        expires_at: Utc::now() + Duration::hours(1),
        client_id: "cid".into(),
        client_secret: "csec".into(),
        broker_url: None,
    });

    store.set_secret("acc-large", &bundle).unwrap();
    let loaded = store.get_secret("acc-large").unwrap().unwrap();
    match loaded {
        SecretBundle::OAuth(t) => {
            assert_eq!(t.access_token, large_access);
            assert_eq!(t.refresh_token, large_refresh);
        }
        _ => panic!("expected OAuth secret"),
    }

    // Overwriting with a smaller secret cleans up stale chunks
    let small = SecretBundle::ApiToken(ApiTokenSecret {
        email: "a@b.com".into(),
        api_token: "short-tok".into(),
    });
    store.set_secret("acc-large", &small).unwrap();
    assert_eq!(store.backend().map.lock().unwrap().len(), 1);

    // Deleting removes everything cleanly
    store.delete_secret("acc-large").unwrap();
    assert!(store.backend().map.lock().unwrap().is_empty());
}
