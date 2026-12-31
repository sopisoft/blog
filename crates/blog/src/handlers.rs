use std::{env, error::Error, path::PathBuf};

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use maud::Html;
use rusqlite::Connection;

use crate::{App, db, feeds, images, pages, query, theme::Theme};
use blog::links;

pub async fn index(
    State(app): State<App>,
    headers: HeaderMap,
    Query(params): Query<Vec<(String, String)>>,
) -> Response {
    feed_index(app, headers, params, db::Feed::Articles).await
}

pub async fn shorts(
    State(app): State<App>,
    headers: HeaderMap,
    Query(params): Query<Vec<(String, String)>>,
) -> Response {
    feed_index(app, headers, params, db::Feed::Shorts).await
}

async fn feed_index(
    app: App,
    headers: HeaderMap,
    params: Vec<(String, String)>,
    feed: db::Feed,
) -> Response {
    let theme = Theme::from_headers(&headers);
    let mut parts: Vec<String> = Vec::new();
    for (key, value) in params {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.as_str() {
            "q" => parts.push(value.to_owned()),
            "tag" => {
                let tag = value.trim_start_matches('#').trim();
                if !tag.is_empty() {
                    parts.push(format!("#{tag}"));
                }
            }
            "from" if query::valid_date(value) => parts.push(format!("since:{value}")),
            "to" if query::valid_date(value) => parts.push(format!("until:{value}")),
            _ => {}
        }
    }
    let raw_query: String = parts.join(" ").chars().take(300).collect();
    let parsed = query::parse(&raw_query);
    let semantic = parsed
        .as_ref()
        .map(query::Expr::semantic_query)
        .unwrap_or_default();
    let active_tags = parsed
        .as_ref()
        .map(query::Expr::positive_tags)
        .unwrap_or_default();
    let max_distance = app
        .embedder
        .as_ref()
        .map_or(blog_search::DEFAULT_MAX_DISTANCE, |e| e.max_distance());
    let query_vec = if !semantic.is_empty()
        && let Some(embedder) = &app.embedder
    {
        match embedder.embed_query(&semantic).await {
            Ok(vec) => Some(vec),
            Err(error) => {
                eprintln!(
                    "vector query embedding failed, falling back to keyword search: {error:#}"
                );
                None
            }
        }
    } else {
        None
    };
    let origin = app.origin;
    run_page(app.database, theme, move |db| {
        let posts = db::search_posts(
            db,
            feed,
            parsed.as_ref(),
            query_vec.as_deref(),
            max_distance,
        )?;
        let available_tags = db::all_tags(db, feed)?;
        Ok(Some(pages::index(
            &origin,
            feed,
            &posts,
            &raw_query,
            &active_tags,
            &available_tags,
            theme,
        )))
    })
    .await
}

pub async fn article(
    State(app): State<App>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    if let Some(md_slug) = slug.strip_suffix(".md") {
        return article_markdown(app, md_slug.to_owned()).await;
    }
    let origin = app.origin;
    let theme = Theme::from_headers(&headers);
    let response = run_page(app.database, theme, move |db| {
        let Some(mut post) = db::post(db, &slug)? else {
            return Ok(None);
        };
        if let Some(html) = &mut post.html {
            let targets = db::article_targets(db)?;
            *html = links::resolve(html, &targets)?;
            *html = app.images.rewrite(html)?;
        }
        Ok(Some(pages::article(&origin, &post, theme)))
    })
    .await;
    no_store(response)
}

async fn article_markdown(app: App, slug: String) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        let db = Connection::open(app.database)?;
        Ok::<_, rusqlite::Error>(
            db::post(&db, &slug)?.map(|detail| feeds::post_markdown(&app.origin, &detail)),
        )
    })
    .await;
    match result {
        Ok(Ok(Some(md))) => (
            [
                (header::CONTENT_TYPE, "text/markdown; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=300"),
            ],
            md,
        )
            .into_response(),
        Ok(Ok(None)) => (StatusCode::NOT_FOUND, "Not Found\n").into_response(),
        error => {
            eprintln!("could not render markdown post: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn rss(State(app): State<App>) -> Response {
    serve_feed(app, 50, "application/xml; charset=utf-8", feeds::rss_xml).await
}

pub async fn sitemap(State(app): State<App>) -> Response {
    serve_feed(
        app,
        1000,
        "application/xml; charset=utf-8",
        feeds::sitemap_xml,
    )
    .await
}

pub async fn llms(State(app): State<App>) -> Response {
    serve_feed(app, 200, "text/plain; charset=utf-8", feeds::llms_txt).await
}

pub async fn og_image(State(app): State<App>, Path(file): Path<String>) -> Response {
    let Some(stem) = file.strip_suffix(".png") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let key = if stem == "site" {
        "__site__".to_owned()
    } else {
        stem.to_owned()
    };
    let result = tokio::task::spawn_blocking(move || {
        let db = Connection::open(app.database)?;
        db::og_image(&db, &key)
    })
    .await;
    match result {
        Ok(Ok(Some(png))) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=3600"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            png,
        )
            .into_response(),
        Ok(Ok(None)) => StatusCode::NOT_FOUND.into_response(),
        error => {
            eprintln!("could not serve og image: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn serve_feed(
    app: App,
    limit: usize,
    content_type: &'static str,
    format: fn(&str, &[db::FeedEntry]) -> String,
) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        let db = Connection::open(app.database)?;
        let entries = db::feed_entries(&db, limit)?;
        Ok::<_, rusqlite::Error>(format(&app.origin, &entries))
    })
    .await;
    match result {
        Ok(Ok(body)) => (
            [
                (header::CONTENT_TYPE, content_type),
                (header::CACHE_CONTROL, "public, max-age=300"),
            ],
            body,
        )
            .into_response(),
        error => {
            eprintln!("could not render feed: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn media(
    State(app): State<App>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    let theme = Theme::from_headers(&headers);
    let id = images::valid_id(&token)
        .then(|| app.images.get(&token))
        .flatten();
    let Some(id) = id else {
        return no_store(not_found_with_theme(theme));
    };
    let result = tokio::task::spawn_blocking(move || {
        let mime = db::image_mime(&Connection::open(app.database)?, &id)?;
        Ok::<_, rusqlite::Error>(mime.and_then(|mime| {
            let root = env::var_os("MEDIA_DIR")
                .map_or_else(|| PathBuf::from("cms-data/media"), PathBuf::from);
            std::fs::read(root.join(id)).ok().map(|bytes| (mime, bytes))
        }))
    })
    .await;
    let response = match result {
        Ok(Ok(Some((mime, bytes)))) => (
            [
                (header::CONTENT_TYPE, mime.as_str()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Ok(Ok(None)) => not_found_with_theme(theme),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    no_store(response)
}

fn no_store(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    response
}

async fn run_page(
    path: PathBuf,
    theme: Theme,
    render: impl FnOnce(&Connection) -> Result<Option<Html>, Box<dyn Error + Send + Sync>>
    + Send
    + 'static,
) -> Response {
    let result = tokio::task::spawn_blocking(move || render(&Connection::open(path)?)).await;
    match result {
        Ok(Ok(Some(page))) => ([(header::VARY, "Cookie")], page).into_response(),
        Ok(Ok(None)) => not_found_with_theme(theme),
        error => {
            eprintln!("could not render article page: {error:?}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                [(header::VARY, "Cookie")],
                pages::message("記事を読み込めませんでした", theme),
            )
                .into_response()
        }
    }
}

pub async fn not_found(headers: HeaderMap) -> Response {
    not_found_with_theme(Theme::from_headers(&headers))
}

fn not_found_with_theme(theme: Theme) -> Response {
    (
        StatusCode::NOT_FOUND,
        [(header::VARY, "Cookie")],
        pages::message("ページが見つかりません", theme),
    )
        .into_response()
}
