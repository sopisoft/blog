use std::collections::HashMap;

use axum::{
    Form, Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    AppState, WebError, WebResult, bad, render,
    store::{DRAFTS, Metadata, Store},
};

use super::articles::current;

#[derive(Deserialize)]
pub struct PreviewEdit {
    pub revision: String,
    pub title: String,
    pub source: String,
    #[serde(default)]
    pub files: Option<String>,
}

fn post_targets(
    store: &Store,
    current_id: Option<(&str, &Metadata)>,
) -> HashMap<String, blog::links::Target> {
    let mut targets = HashMap::new();
    if let Ok(ids) = store.slugs(DRAFTS) {
        for id in ids {
            if let Ok(Some(draft)) = store.article(DRAFTS, &id) {
                targets.insert(
                    id.clone(),
                    blog::links::Target {
                        slug: draft.metadata.public_slug(&id).to_owned(),
                        title: draft.metadata.title,
                    },
                );
            }
        }
    }
    if let Some((id, meta)) = current_id {
        targets.insert(
            id.to_owned(),
            blog::links::Target {
                slug: meta.public_slug(id).to_owned(),
                title: meta.title.clone(),
            },
        );
    }
    targets
}

pub fn preview_page(
    store: &Store,
    current_id: Option<&str>,
    metadata: &Metadata,
    rendered_html: &str,
) -> String {
    let targets = post_targets(store, current_id.map(|id| (id, metadata)));
    let resolved =
        blog::links::resolve(rendered_html, &targets).unwrap_or_else(|_| rendered_html.to_owned());
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    blog::preview_document(
        &blog::ArticleView {
            slug: None,
            title: &metadata.title,
            published_at: metadata.published_at.as_deref(),
            tags: &metadata.tags,
            html: Some(&resolved),
            text: "",
        },
        &nonce,
    )
}

pub async fn live_preview(
    State(state): AppState,
    Path(slug): Path<String>,
    Form(input): Form<PreviewEdit>,
) -> WebResult {
    let _permit = state.previews.try_acquire().map_err(|_| {
        WebError(
            StatusCode::TOO_MANY_REQUESTS,
            "プレビューを生成中です。".into(),
        )
    })?;
    let mut article = {
        let _guard = state.write.lock().await;
        current(&state.store, &slug, &input.revision)?
    };
    if input.title.chars().count() > 160 || input.source.len() > 128 * 1024 {
        return Err(bad("タイトルは160文字、原稿は128 KiBまでです。"));
    }
    let overrides = match input.files {
        Some(raw) if !raw.is_empty() => {
            if raw.len() > 512 * 1024 {
                return Err(bad("編集中ファイルの合計は512 KiBまでです。"));
            }
            serde_json::from_str::<HashMap<String, String>>(&raw)
                .map_err(|_| bad("編集中ファイルの形式が不正です。"))?
        }
        _ => HashMap::new(),
    };
    article.metadata.title = input.title;
    article.source = input.source;
    let result = match render::render_with_overrides(&article, &state.store.media_dir(), overrides)
        .await
    {
        Ok(rendered) => {
            serde_json::json!({ "html": preview_page(&state.store, Some(&slug), &article.metadata, &rendered.html) })
        }
        Err(error) => serde_json::json!({ "error": error.to_string() }),
    };
    Ok(Json(result).into_response())
}
