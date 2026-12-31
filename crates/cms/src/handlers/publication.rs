use anyhow::Result;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};

use crate::{
    WebError, WebResult, bad, missing,
    store::{Article, DRAFTS, PUBLIC, Store},
    sync, valid_slug, views,
};

pub struct Publication {
    pub live: Option<String>,
    pub label: &'static str,
}

pub fn publication(
    store: &Store,
    slug: &str,
    draft: &Article,
    indexed: Option<&str>,
) -> Result<Publication> {
    let live = indexed
        .map(|reference| store.revision(reference, slug))
        .transpose()?
        .flatten();
    let desired = store.revision(PUBLIC, slug)?;
    let label = if live != desired {
        if desired.is_some() {
            "公開の反映待ち"
        } else {
            "非公開の反映待ち"
        }
    } else if let Some(reference) = indexed
        && let Some(mut article) = store.article(reference, slug)?
    {
        article.metadata.published_at = draft.metadata.published_at.clone();
        if article.source == draft.source && article.metadata == draft.metadata {
            "公開済み"
        } else {
            "未公開の変更あり"
        }
    } else {
        "下書き"
    };
    Ok(Publication { live, label })
}

pub fn validate_public_slug(store: &Store, key: &str, slug: &str) -> Result<(), WebError> {
    if !valid_slug(slug) {
        return Err(bad("URL には小文字・数字・ハイフンを使ってください。"));
    }
    for branch in [DRAFTS, PUBLIC] {
        for other in store.slugs(branch)? {
            if other != key
                && store
                    .article(branch, &other)?
                    .is_some_and(|article| article.metadata.public_slug(&other) == slug)
            {
                return Err(WebError(
                    StatusCode::CONFLICT,
                    "この URL の記事はすでにあります。".into(),
                ));
            }
        }
    }
    let legacy = (|| -> Result<bool> {
        let db = rusqlite::Connection::open(&store.database)?;
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM posts WHERE slug = ?1 AND NOT EXISTS (SELECT 1 FROM cms_articles WHERE slug = ?1))",
            [slug],
            |row| row.get(0),
        )?)
    })()?;
    if legacy {
        return Err(WebError(
            StatusCode::CONFLICT,
            "既存の記事がこの URL を使用しています。".into(),
        ));
    }
    Ok(())
}

pub fn load(store: &Store, slug: &str) -> Result<Article, WebError> {
    if !valid_slug(slug) {
        return Err(missing());
    }
    store.article(DRAFTS, slug)?.ok_or_else(missing)
}

pub fn current(store: &Store, slug: &str, revision: &str) -> Result<Article, WebError> {
    let article = load(store, slug)?;
    if store.draft_version(slug)?.as_deref() != Some(revision) {
        return Err(WebError(
            StatusCode::CONFLICT,
            "別の編集が保存されています。入力をコピーし、記事を開き直してください。".into(),
        ));
    }
    Ok(article)
}

pub fn redirect(slug: &str) -> Response {
    Redirect::to(&format!("/articles/{slug}")).into_response()
}

pub fn editor(
    store: &Store,
    slug: &str,
    article: &Article,
    preview: Option<&str>,
    error: Option<&str>,
) -> WebResult {
    let revision = store.draft_version(slug)?.ok_or_else(missing)?;
    let saved = load(store, slug)?;
    let published = publication(
        store,
        slug,
        &saved,
        sync::indexed_revision(store)?.as_deref(),
    )?;
    let mut all_tags = std::collections::BTreeSet::new();
    let mut articles = Vec::new();
    for other in store.slugs(DRAFTS)? {
        if let Some(draft) = store.article(DRAFTS, &other)? {
            for tag in &draft.metadata.tags {
                all_tags.insert(tag.clone());
            }
            articles.push(serde_json::json!({
                "id": other,
                "slug": draft.metadata.public_slug(&other),
                "title": draft.metadata.title,
            }));
        }
    }
    let result = Json(serde_json::json!({
        "kind":"editor", "slug":slug, "title":article.metadata.title,
        "urlSlug":article.metadata.public_slug(slug),
        "description":article.metadata.description.as_deref().unwrap_or(""),
        "tags":article.metadata.tags,
        "allTags":all_tags.into_iter().collect::<Vec<_>>(),
        "articles":articles,
        "source":article.source,
        "revision":revision, "status":published.label, "publishedRevision":published.live,
        "pending":sync::pending(store)?,
        "dirty":saved.source != article.source || saved.metadata != article.metadata,
        "media": views::files(&article.metadata.media),
        "history": store.history(slug)?, "preview":preview, "error":error,
    }));
    Ok((
        if error.is_some() {
            StatusCode::UNPROCESSABLE_ENTITY
        } else {
            StatusCode::OK
        },
        result,
    )
        .into_response())
}
