use serde::Deserialize;
use serde_json::{Value, json};

use crate::{App, assets, handlers::articles::current, render, store::PUBLIC, sync};

#[derive(Deserialize)]
struct PublishArg {
    slug: String,
    revision: String,
}

pub async fn publish_article(state: &App, args: Value) -> Result<Value, String> {
    let input: PublishArg = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let _guard = state.write.lock().await;
    let store = &state.store;
    let mut article = current(store, &input.slug, &input.revision).map_err(|e| e.1)?;
    if sync::pending(store).map_err(|e| e.to_string())? {
        return Err("Another publication is still pending sync.".into());
    }
    render::render(&article, &store.media_dir())
        .await
        .map_err(|e| e.to_string())?;
    let date: String = rusqlite::Connection::open(&store.database)
        .and_then(|db| {
            db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |row| {
                row.get(0)
            })
        })
        .map_err(|e| e.to_string())?;
    article.metadata.published_at = store
        .article(PUBLIC, &input.slug)
        .map_err(|e| e.to_string())?
        .and_then(|post| post.metadata.published_at)
        .or(Some(date));
    store
        .change(PUBLIC, &input.slug, Some(&article), "Publish via MCP")
        .map_err(|e| e.to_string())?;
    sync::publish_pending(store)
        .await
        .map_err(|e| e.to_string())?;
    let _ = assets::gc(store);
    Ok(json!({
        "slug": input.slug,
        "url_slug": article.metadata.public_slug(&input.slug),
        "published_at": article.metadata.published_at,
        "status": "公開済み",
    }))
}

#[derive(Deserialize)]
struct SearchArg {
    query: String,
    limit: Option<usize>,
}

pub async fn search_posts(state: &App, args: Value) -> Result<Value, String> {
    let input: SearchArg = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let limit = input.limit.unwrap_or(10).clamp(1, 50) as i64;
    let pattern = format!("%{}%", input.query.trim());
    let db_path = state.store.database.clone();
    let rows = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<Value>> {
        let db = rusqlite::Connection::open(db_path)?;
        let mut stmt = db.prepare(
            "SELECT slug, title, published_at, tags FROM posts
             WHERE title LIKE ?1 OR body LIKE ?1 OR tags LIKE ?1
             ORDER BY published_at DESC LIMIT ?2",
        )?;
        let items = stmt
            .query_map(rusqlite::params![pattern, limit], |row| {
                Ok(json!({
                    "slug": row.get::<_, String>(0)?,
                    "title": row.get::<_, String>(1)?,
                    "published_at": row.get::<_, String>(2)?,
                    "tags": row.get::<_, String>(3)?,
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(json!({ "posts": rows }))
}
