use axum::{
    Form, Json,
    extract::{Path, State},
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    AppState, WebError, WebResult, missing,
    store::{Article, DRAFTS, HistoryEntry, Store},
    valid_slug, views,
};

use super::articles::{current, redirect, validate_public_slug};

#[derive(Deserialize)]
pub struct Restore {
    revision: String,
    commit: String,
}

fn historical_article(
    store: &Store,
    slug: &str,
    commit: &str,
) -> Result<(HistoryEntry, Article), WebError> {
    let entry = store
        .history(slug)?
        .into_iter()
        .find(|entry| entry.id == commit)
        .ok_or_else(missing)?;
    let article = store.article(&entry.id, slug)?.ok_or_else(missing)?;
    Ok((entry, article))
}

pub async fn review_history(
    State(state): AppState,
    Path((slug, commit)): Path<(String, String)>,
) -> WebResult {
    let _guard = state.write.lock().await;
    if !valid_slug(&slug) {
        return Err(missing());
    }
    let store = &state.store;
    let revision = store.draft_version(&slug)?.ok_or_else(missing)?;
    let entries = store.history(&slug)?;
    let index = entries
        .iter()
        .position(|entry| entry.id == commit)
        .ok_or_else(missing)?;
    let entry = &entries[index];
    let article = store.article(&entry.id, &slug)?.ok_or_else(missing)?;
    let draft = store.article(DRAFTS, &slug)?.ok_or_else(missing)?;
    let previous = if let Some(prev_entry) = entries.get(index + 1)
        && let Some(prev_article) = store.article(&prev_entry.id, &slug)?
    {
        Some(serde_json::json!({
            "entry": prev_entry,
            "title": prev_article.metadata.title,
            "urlSlug": prev_article.metadata.public_slug(&slug),
            "source": prev_article.source,
        }))
    } else {
        None
    };
    Ok(Json(serde_json::json!({
        "kind": "history",
        "slug": slug,
        "revision": revision,
        "entry": entry,
        "title": article.metadata.title,
        "source": article.source,
        "urlSlug": article.metadata.public_slug(&slug),
        "media": views::files(&article.metadata.media),
        "current": {
            "title": draft.metadata.title,
            "urlSlug": draft.metadata.public_slug(&slug),
            "source": draft.source,
        },
        "previous": previous,
    }))
    .into_response())
}

pub async fn restore(
    State(state): AppState,
    Path(slug): Path<String>,
    Form(input): Form<Restore>,
) -> WebResult {
    let _guard = state.write.lock().await;
    current(&state.store, &slug, &input.revision)?;
    let (_, article) = historical_article(&state.store, &slug, &input.commit)?;
    validate_public_slug(&state.store, &slug, article.metadata.public_slug(&slug))?;
    state
        .store
        .change(DRAFTS, &slug, Some(&article), "Restore")?;
    Ok(redirect(&slug))
}
