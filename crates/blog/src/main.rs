mod db;
mod feeds;
mod handlers;
mod images;
mod pages;
mod query;
mod security;
mod theme;

use std::{env, error::Error, path::PathBuf, time::Duration};

use axum::{Router, http::header, middleware, response::IntoResponse, routing::get};

#[derive(Clone)]
pub struct App {
    pub database: PathBuf,
    pub origin: String,
    pub images: images::ImageUrls,
    pub embedder: Option<blog_search::GeminiEmbedder>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let origin = env::var("PUBLIC_ORIGIN")
        .map_err(|_| "PUBLIC_ORIGIN environment variable must be set")?
        .trim()
        .trim_end_matches('/')
        .to_owned();
    if origin.is_empty() {
        return Err("PUBLIC_ORIGIN environment variable must not be empty".into());
    }
    let database =
        env::var_os("DATABASE_PATH").map_or_else(|| PathBuf::from("blog.sqlite3"), PathBuf::from);
    db::initialize(&database)?;

    let router = Router::new()
        .route("/", get(handlers::index))
        .route("/shorts", get(handlers::shorts))
        .route("/posts/{slug}", get(handlers::article))
        .route("/rss.xml", get(handlers::rss))
        .route("/sitemap.xml", get(handlers::sitemap))
        .route("/llms.txt", get(handlers::llms))
        .route("/og/{file}", get(handlers::og_image))
        .route("/assets/styles.css", get(styles))
        .route("/assets/navigation.js", get(navigation_script))
        .route("/favicon.svg", get(favicon))
        .route("/embeds/youtube/{id}", get(youtube_oembed::dimensions))
        .route("/media/{token}", get(handlers::media))
        .fallback(handlers::not_found)
        .layer(middleware::from_fn(security::headers))
        .with_state(App {
            database,
            origin,
            images: images::ImageUrls::new(Duration::from_secs(30 * 24 * 60 * 60)),
            embedder: blog_search::GeminiEmbedder::from_env(),
        });
    let ip = env::var("IP").unwrap_or_else(|_| "0.0.0.0".into());
    let port = env::var("PORT")
        .unwrap_or_else(|_| "3000".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((ip.as_str(), port)).await?;
    axum::serve(listener, router).await?;
    Ok(())
}

async fn styles() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        blog::STYLES_CSS,
    )
}

async fn navigation_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("../dist/navigation.js"),
    )
}

async fn favicon() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        include_str!("web/favicon.svg"),
    )
}
