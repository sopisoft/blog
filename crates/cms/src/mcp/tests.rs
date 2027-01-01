use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::{Mutex, Semaphore};

use crate::{App, auth::Auth, store::Store, sync};

use super::{McpAuth, auth::McpToken};

const VALID_TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn test_app(token: Option<&str>) -> (TempDir, Arc<App>) {
    let dir = TempDir::new().unwrap();
    let store = Store {
        directory: dir.path().join("cms-data"),
        database: dir.path().join("blog.sqlite3"),
    };
    std::fs::create_dir_all(&store.directory).unwrap();
    store.initialize().unwrap();
    sync::initialize(&store).unwrap();
    let auth = Auth::new(
        "http://localhost:3001",
        true,
        store.directory.join("auth.json"),
        &store.directory.join("passkeys.json"),
    )
    .unwrap();
    let state = Arc::new(App {
        origin: auth.canonical_origin(),
        auth,
        store,
        mcp_auth: McpAuth::combine(token.map(|t| McpToken::parse(t).unwrap()), None),
        write: Mutex::new(()),
        previews: Semaphore::new(2),
        lsp_sessions: Arc::new(Semaphore::new(4)),
    });
    (dir, state)
}

async fn send(
    state: &Arc<App>,
    token: Option<&str>,
    origin: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if let Some(t) = token {
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {t}")).unwrap(),
        );
    }
    if let Some(o) = origin {
        headers.insert(header::ORIGIN, HeaderValue::from_str(o).unwrap());
    }
    let res = super::handle(
        State(Arc::clone(state)),
        headers,
        Bytes::from(serde_json::to_vec(&body).unwrap()),
    )
    .await;
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}

#[test]
fn rejects_weak_tokens() {
    assert!(McpToken::parse("short-token").is_err());
    assert!(McpToken::parse("has space in token 0123456789abcdef").is_err());
    assert!(McpToken::parse(VALID_TOKEN).is_ok());
}

#[tokio::test]
async fn disabled_when_token_unset() {
    let (_dir, state) = test_app(None);
    let (status, _) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn enforces_bearer_token_and_origin() {
    let (_dir, state) = test_app(Some(VALID_TOKEN));
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });

    assert_eq!(
        send(&state, None, None, ping.clone()).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(&state, Some("wrong"), None, ping.clone()).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(
            &state,
            Some(VALID_TOKEN),
            Some("https://evil.example"),
            ping.clone()
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            &state,
            Some(VALID_TOKEN),
            Some("http://localhost:3001"),
            ping
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn lifecycle_and_article_crud() {
    let (_dir, state) = test_app(Some(VALID_TOKEN));

    let (status, init) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(init["result"]["serverInfo"]["name"], "blog-cms");

    let (status, _) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);

    let (status, list) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 6);

    let (_, created) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "create_article",
                "arguments": { "slug": "mcp-post", "title": "MCP Post", "source": "Hello" }
            }
        }),
    )
    .await;
    assert_eq!(created["result"]["isError"], false);
    let payload: Value =
        serde_json::from_str(created["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let id = payload["id"].as_str().unwrap().to_owned();
    assert!(
        uuid::Uuid::parse_str(&id).is_ok(),
        "expected UUID id, got {id}"
    );
    assert_eq!(payload["url_slug"], "mcp-post");
    let rev = payload["revision"].as_str().unwrap().to_owned();

    let (_, saved) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "save_article",
                "arguments": {
                    "slug": id,
                    "revision": rev,
                    "source": "Updated body",
                    "tags": ["Rust", "short"]
                }
            }
        }),
    )
    .await;
    assert_eq!(saved["result"]["isError"], false);

    let (_, fetched) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "get_article", "arguments": { "slug": id } }
        }),
    )
    .await;
    let article: Value =
        serde_json::from_str(fetched["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(article["source"], "Updated body");
    assert_eq!(article["tags"], json!(["Rust", "short"]));
}

#[tokio::test]
async fn search_posts_matches_title_body_and_cms_post_tags() {
    let (_dir, state) = test_app(Some(VALID_TOKEN));
    {
        let db = rusqlite::Connection::open(&state.store.database).unwrap();
        db.execute(
            "INSERT INTO posts (slug, title, body, published_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                "rust-notes",
                "Rust Notes",
                "Ownership and borrowing",
                "2026-01-02T00:00:00Z"
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO cms_post_tags (slug, tag) VALUES (?1, ?2), (?1, ?3)",
            rusqlite::params!["rust-notes", "Rust", "Systems"],
        )
        .unwrap();
    }

    let (status, res) = send(
        &state,
        Some(VALID_TOKEN),
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "search_posts",
                "arguments": { "query": "Systems" }
            }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["result"]["isError"], false, "{res}");
    let payload: Value =
        serde_json::from_str(res["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        payload["posts"],
        json!([{
            "slug": "rust-notes",
            "title": "Rust Notes",
            "published_at": "2026-01-02T00:00:00Z",
            "tags": ["Rust", "Systems"],
        }])
    );
}
