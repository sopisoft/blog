use anyhow::Result;
use axum::{
    Form, Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Redirect},
};
use serde::Deserialize;

use crate::{
    AppState, WebResult, bad, render,
    store::{Article, DRAFTS, Metadata, PUBLIC, Store},
    sync, valid_slug,
};

pub use super::publication::{current, load, publication, redirect, validate_public_slug};

use super::{preview::preview_page, publication::editor};

pub async fn index(State(state): AppState) -> WebResult {
    let _guard = state.write.lock().await;
    let store = &state.store;
    let synced = sync::indexed_revision(store)?;
    let mut articles = Vec::new();
    for slug in store.slugs(DRAFTS)? {
        let draft = load(store, &slug)?;
        let pub_state = publication(store, &slug, &draft, synced.as_deref())?;
        articles.push((slug, draft.metadata, pub_state.label));
    }
    Ok(Json(
        serde_json::json!({"kind":"index","articles": articles,"pending":sync::pending(store)?}),
    )
    .into_response())
}

#[derive(Deserialize)]
pub struct New {
    #[serde(default)]
    slug: String,
    #[serde(default)]
    title: String,
}

pub async fn create(State(state): AppState, Form(input): Form<New>) -> WebResult {
    let _guard = state.write.lock().await;
    let id = uuid::Uuid::new_v4().to_string();
    let custom_slug = input.slug.trim();
    let url_slug = if custom_slug.is_empty() {
        None
    } else {
        if !valid_slug(custom_slug) {
            return Err(bad("URL には小文字・数字・ハイフンを使ってください。"));
        }
        validate_public_slug(&state.store, "", custom_slug)?;
        Some(custom_slug.to_owned())
    };
    let custom_title = input.title.trim();
    let title = if !custom_title.is_empty() {
        if custom_title.chars().count() > 160 {
            return Err(bad("タイトルは160文字までです。"));
        }
        custom_title.to_owned()
    } else if let Some(slug) = &url_slug {
        slug.clone()
    } else {
        "無題の記事".to_owned()
    };
    let article = Article {
        source: String::new(),
        metadata: Metadata {
            title,
            url_slug,
            description: None,
            published_at: None,
            tags: Vec::new(),
            media: Vec::new(),
        },
    };
    state.store.change(DRAFTS, &id, Some(&article), "Create")?;
    Ok(redirect(&id))
}

pub async fn edit(State(state): AppState, Path(slug): Path<String>) -> WebResult {
    let _guard = state.write.lock().await;
    editor(&state.store, &slug, &load(&state.store, &slug)?, None, None)
}

#[derive(Deserialize)]
pub struct Edit {
    pub revision: String,
    pub title: String,
    pub url_slug: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Option<String>,
    pub source: String,
    pub action: String,
}

fn parse_tags(raw: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for part in raw.split(',') {
        let tag = part.trim();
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

pub async fn update(
    State(state): AppState,
    Path(slug): Path<String>,
    Form(input): Form<Edit>,
) -> WebResult {
    let _guard = state.write.lock().await;
    let store = &state.store;
    let mut article = match current(store, &slug, &input.revision) {
        Ok(article) => article,
        Err(error) if error.0 == StatusCode::CONFLICT => {
            return Ok((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "kind":"conflict","slug":slug,"title":input.title,"urlSlug":input.url_slug,
                    "source":input.source
                })),
            )
                .into_response());
        }
        Err(error) => return Err(error),
    };
    article.metadata.title = input.title.trim().to_owned();
    article.source = input.source;
    if let Some(url_slug) = input.url_slug {
        article.metadata.url_slug = (url_slug != slug).then_some(url_slug);
    }
    if let Some(description) = input.description {
        let trimmed = description.trim();
        if trimmed.chars().count() > 200 {
            return editor(
                store,
                &slug,
                &article,
                None,
                Some("概要（description）は200文字までです。"),
            );
        }
        article.metadata.description = (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }
    if let Some(tags) = input.tags {
        article.metadata.tags = parse_tags(&tags);
    }
    if let Err(error) = validate_public_slug(store, &slug, article.metadata.public_slug(&slug)) {
        if error.0.is_server_error() {
            return Err(error);
        }
        return editor(store, &slug, &article, None, Some(&error.1));
    }
    if article.metadata.title.is_empty()
        || article.metadata.title.chars().count() > 160
        || article.source.len() > 128 * 1024
    {
        return editor(
            store,
            &slug,
            &article,
            None,
            Some("タイトルは160文字、原稿は128 KiBまでです。"),
        );
    }
    if input.action == "save" {
        store.change(DRAFTS, &slug, Some(&article), "Save")?;
        if let Err(error) = crate::assets::gc(store) {
            eprintln!("CMS binary GC failed: {error:#}");
        }
        return Ok(redirect(&slug));
    }
    if !matches!(input.action.as_str(), "preview" | "publish") {
        return Err(bad("操作が無効です。"));
    }
    if input.action == "publish" && sync::pending(store)? {
        return editor(
            store,
            &slug,
            &article,
            None,
            Some(
                "前の公開操作が反映待ちです。入力を保存し、記事一覧から反映を再試行してください。",
            ),
        );
    }
    let rendered = match render::render(&article, &store.media_dir()).await {
        Ok(rendered) => rendered,
        Err(error) => return editor(store, &slug, &article, None, Some(&error.to_string())),
    };
    if input.action == "preview" {
        let preview = preview_page(store, Some(&slug), &article.metadata, &rendered.html);
        return editor(store, &slug, &article, Some(&preview), None);
    }
    store.change(DRAFTS, &slug, Some(&article), "Save")?;
    let date = (|| -> Result<String> {
        let db = rusqlite::Connection::open(&store.database)?;
        Ok(
            db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |row| {
                row.get(0)
            })?,
        )
    })()?;
    article.metadata.published_at = store
        .article(PUBLIC, &slug)?
        .and_then(|post| post.metadata.published_at)
        .or(Some(date));
    store.change(PUBLIC, &slug, Some(&article), "Publish")?;
    finish_publication(store, &slug).await
}

async fn finish_publication(store: &Store, slug: &str) -> WebResult {
    if let Err(error) = sync::publish_pending(store).await {
        eprintln!("CMS publication remains pending: {error:#}");
        return editor(
            store,
            slug,
            &load(store, slug)?,
            None,
            Some("公開内容の反映に失敗しました。記事一覧から再試行できます。"),
        );
    }
    if let Err(error) = crate::assets::gc(store) {
        eprintln!("CMS binary GC failed: {error:#}");
    }
    Ok(redirect(slug))
}

#[derive(Deserialize)]
pub struct Unpublish {
    revision: String,
    published_revision: String,
}

pub async fn unpublish(
    State(state): AppState,
    Path(slug): Path<String>,
    Form(input): Form<Unpublish>,
) -> WebResult {
    let _guard = state.write.lock().await;
    let store = &state.store;
    let article = current(store, &slug, &input.revision)?;
    if sync::pending(store)? {
        return editor(
            store,
            &slug,
            &article,
            None,
            Some("前の公開操作が反映待ちです。記事一覧から反映を再試行してください。"),
        );
    }
    if store.revision(PUBLIC, &slug)?.as_deref() != Some(&input.published_revision) {
        return editor(
            store,
            &slug,
            &article,
            None,
            Some("公開状態が更新されました。現在の状態を確認してください。"),
        );
    }
    store.change(PUBLIC, &slug, None, "Unpublish")?;
    finish_publication(store, &slug).await
}

pub async fn retry_sync(State(state): AppState) -> WebResult {
    let _guard = state.write.lock().await;
    sync::publish_pending(&state.store).await?;
    Ok(Redirect::to("/").into_response())
}
