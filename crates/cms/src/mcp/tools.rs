use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    App, assets,
    handlers::articles::{current, load, publication, validate_public_slug},
    store::{Article, DRAFTS, Metadata},
    sync, valid_slug,
};

use super::publish;

pub async fn call(state: &App, name: &str, args: Value) -> Result<Value, String> {
    match name {
        "list_articles" => list_articles(state).await,
        "get_article" => get_article(state, args).await,
        "create_article" => create_article(state, args).await,
        "save_article" => save_article(state, args).await,
        "publish_article" => publish::publish_article(state, args).await,
        "search_posts" => publish::search_posts(state, args).await,
        _ => Err(format!("Unknown tool: {name}")),
    }
}

async fn list_articles(state: &App) -> Result<Value, String> {
    let _guard = state.write.lock().await;
    let store = &state.store;
    let synced = sync::indexed_revision(store).map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for slug in store.slugs(DRAFTS).map_err(|e| e.to_string())? {
        let draft = load(store, &slug).map_err(|e| e.1)?;
        let pub_state =
            publication(store, &slug, &draft, synced.as_deref()).map_err(|e| e.to_string())?;
        items.push(json!({
            "slug": slug,
            "url_slug": draft.metadata.public_slug(&slug),
            "title": draft.metadata.title,
            "tags": draft.metadata.tags,
            "published_at": draft.metadata.published_at,
            "status": pub_state.label,
        }));
    }
    let pending = sync::pending(store).map_err(|e| e.to_string())?;
    Ok(json!({ "articles": items, "pending": pending }))
}

#[derive(Deserialize)]
struct SlugArg {
    slug: String,
}

async fn get_article(state: &App, args: Value) -> Result<Value, String> {
    let input: SlugArg = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let _guard = state.write.lock().await;
    let store = &state.store;
    let draft = load(store, &input.slug).map_err(|e| e.1)?;
    let revision = store
        .draft_version(&input.slug)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Article revision not found".to_owned())?;
    let synced = sync::indexed_revision(store).map_err(|e| e.to_string())?;
    let pub_state =
        publication(store, &input.slug, &draft, synced.as_deref()).map_err(|e| e.to_string())?;
    Ok(json!({
        "slug": input.slug,
        "url_slug": draft.metadata.public_slug(&input.slug),
        "revision": revision,
        "title": draft.metadata.title,
        "description": draft.metadata.description,
        "tags": draft.metadata.tags,
        "published_at": draft.metadata.published_at,
        "status": pub_state.label,
        "source": draft.source,
        "media": draft.metadata.media,
    }))
}

#[derive(Deserialize)]
struct CreateArg {
    slug: Option<String>,
    title: Option<String>,
    description: Option<String>,
    source: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

async fn create_article(state: &App, args: Value) -> Result<Value, String> {
    let input: CreateArg = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let _guard = state.write.lock().await;
    let store = &state.store;
    let id = uuid::Uuid::new_v4().to_string();
    let url_slug = match input
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(slug) => {
            if !valid_slug(slug) {
                return Err("Slug must use lowercase ASCII letters, digits, and hyphens.".into());
            }
            validate_public_slug(store, "", slug).map_err(|e| e.1)?;
            Some(slug.to_owned())
        }
        None => None,
    };
    let title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .or(url_slug.as_deref())
        .unwrap_or("無題の記事")
        .to_owned();
    let source = input.source.unwrap_or_default();
    validate_content(&title, &source)?;
    let description = sanitize_description(input.description)?;
    let article = Article {
        source,
        metadata: Metadata {
            title: title.clone(),
            url_slug,
            description,
            published_at: None,
            tags: sanitize_tags(input.tags),
            media: Vec::new(),
        },
    };
    store
        .change(DRAFTS, &id, Some(&article), "Create via MCP")
        .map_err(|e| e.to_string())?;
    let revision = store
        .draft_version(&id)
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(json!({
        "id": id,
        "slug": id,
        "url_slug": article.metadata.public_slug(&id),
        "revision": revision,
        "title": title,
    }))
}

#[derive(Deserialize)]
struct SaveArg {
    slug: String,
    revision: String,
    title: Option<String>,
    url_slug: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    source: Option<String>,
}

async fn save_article(state: &App, args: Value) -> Result<Value, String> {
    let input: SaveArg = serde_json::from_value(args).map_err(|e| e.to_string())?;
    let _guard = state.write.lock().await;
    let store = &state.store;
    let mut article = current(store, &input.slug, &input.revision).map_err(|e| e.1)?;
    if let Some(title) = input.title {
        article.metadata.title = title.trim().to_owned();
    }
    if let Some(source) = input.source {
        article.source = source;
    }
    if let Some(url_slug) = input.url_slug {
        article.metadata.url_slug = (url_slug != input.slug).then_some(url_slug);
    }
    if let Some(description) = input.description {
        article.metadata.description = sanitize_description(Some(description))?;
    }
    if let Some(tags) = input.tags {
        article.metadata.tags = sanitize_tags(tags);
    }
    validate_public_slug(
        store,
        &input.slug,
        article.metadata.public_slug(&input.slug),
    )
    .map_err(|e| e.1)?;
    validate_content(&article.metadata.title, &article.source)?;
    store
        .change(DRAFTS, &input.slug, Some(&article), "Save via MCP")
        .map_err(|e| e.to_string())?;
    let _ = assets::gc(store);
    let revision = store
        .draft_version(&input.slug)
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    Ok(json!({
        "slug": input.slug,
        "url_slug": article.metadata.public_slug(&input.slug),
        "revision": revision,
    }))
}

fn sanitize_description(raw: Option<String>) -> Result<Option<String>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.chars().count() > 200 {
        return Err("Description must be <= 200 chars.".into());
    }
    Ok((!trimmed.is_empty()).then(|| trimmed.to_owned()))
}

fn validate_content(title: &str, source: &str) -> Result<(), String> {
    if title.is_empty() || title.chars().count() > 160 || source.len() > 128 * 1024 {
        return Err("Title must be 1..=160 chars and source <= 128 KiB.".into());
    }
    Ok(())
}

fn sanitize_tags(raw: Vec<String>) -> Vec<String> {
    let mut tags = Vec::new();
    for item in raw {
        let tag = item.trim();
        if tag.is_empty() || tag.chars().count() > 32 || tags.iter().any(|t| t == tag) {
            continue;
        }
        tags.push(tag.to_owned());
        if tags.len() >= 10 {
            break;
        }
    }
    tags
}
