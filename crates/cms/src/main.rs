mod assets;
mod auth;
mod handlers;
mod lsp;
mod mcp;
mod render;
mod store;
mod sync;
mod views;

use std::{env, fs, path::PathBuf, sync::Arc};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use store::Store;
use tokio::sync::Mutex;

pub use handlers::articles::{current, load, publication};

pub struct App {
    pub store: Store,
    pub origin: String,
    pub auth: auth::Auth,
    pub mcp_auth: Option<mcp::McpAuth>,
    pub write: Mutex<()>,
    pub previews: tokio::sync::Semaphore,
    pub lsp_sessions: Arc<tokio::sync::Semaphore>,
}

pub type AppState = State<Arc<App>>;
pub type WebResult = Result<Response, WebError>;

pub struct WebError(pub StatusCode, pub String);

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(serde_json::json!({"kind": "error", "message": self.1})),
        )
            .into_response()
    }
}

impl From<anyhow::Error> for WebError {
    fn from(error: anyhow::Error) -> Self {
        eprintln!("CMS error: {error:#}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "保存状態を確認して、もう一度お試しください。".into(),
        )
    }
}

pub fn bad(message: &str) -> WebError {
    WebError(StatusCode::BAD_REQUEST, message.into())
}

pub fn missing() -> WebError {
    WebError(
        StatusCode::NOT_FOUND,
        "記事またはファイルが見つかりません。".into(),
    )
}

pub fn valid_slug(slug: &str) -> bool {
    slug.len() <= 80
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("render-article") {
        return render::worker();
    }
    serve()
}

#[tokio::main]
async fn serve() -> Result<()> {
    let port = env::var("CMS_PORT")
        .unwrap_or_else(|_| "3001".into())
        .parse::<u16>()?;
    let origin = env::var("CMS_ORIGIN")
        .ok()
        .filter(|origin| !origin.is_empty())
        .unwrap_or_else(|| format!("http://localhost:{port}"));
    let backend_port = env::var("CMS_BACKEND_PORT")
        .unwrap_or_else(|_| "3002".into())
        .parse::<u16>()?;
    let address = env::var("CMS_IP").unwrap_or_else(|_| "127.0.0.1".into());
    let loopback = address
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback());
    let store = Store {
        directory: env::var_os("CMS_DATA_DIR")
            .map_or_else(|| PathBuf::from("cms-data"), PathBuf::from),
        database: env::var_os("DATABASE_PATH")
            .map_or_else(|| PathBuf::from("blog.sqlite3"), PathBuf::from),
    };
    fs::create_dir_all(&store.directory)?;
    let writer = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(store.directory.join(".cms.lock"))?;
    writer
        .try_lock()
        .context("another CMS already manages this content directory")?;
    store.initialize()?;
    let auth = auth::Auth::new(
        &origin,
        loopback,
        env::var_os("CMS_AUTH_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| store.directory.join("auth.json")),
        &store.directory.join("passkeys.json"),
    )?;
    let mcp_auth = mcp::McpAuth::from_env()?;
    let state = Arc::new(App {
        origin: auth.canonical_origin(),
        auth,
        store,
        mcp_auth,
        write: Mutex::new(()),
        previews: tokio::sync::Semaphore::new(2),
        lsp_sessions: Arc::new(tokio::sync::Semaphore::new(4)),
    });
    sync::initialize(&state.store)?;
    assets::initialize(&state.store)?;
    if let Err(error) = assets::gc(&state.store) {
        eprintln!("CMS binary GC failed: {error:#}");
    }
    if let Err(error) = sync::publish_pending(&state.store).await {
        eprintln!("CMS publication remains pending: {error:#}");
    }
    if let Some(embedder) = blog_search::GeminiEmbedder::from_env()
        && embedder.batch_mode() == blog_search::BatchMode::Async
    {
        let db_path = state.store.database.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                if let Err(error) = blog_search::poll_pending_batches(&db_path, &embedder).await {
                    eprintln!("CMS embedding batch poll failed: {error:#}");
                }
            }
        });
    }

    let app = Router::new()
        .route("/", get(handlers::articles::index))
        .route(
            "/articles",
            get(handlers::articles::index).post(handlers::articles::create),
        )
        .route(
            "/articles/{slug}",
            get(handlers::articles::edit).post(handlers::articles::update),
        )
        .route(
            "/articles/{slug}/unpublish",
            post(handlers::articles::unpublish),
        )
        .route("/articles/{slug}/restore", post(handlers::history::restore))
        .route(
            "/articles/{slug}/history/{commit}",
            get(handlers::history::review_history),
        )
        .route(
            "/articles/{slug}/preview",
            post(handlers::preview::live_preview),
        )
        .route("/articles/{slug}/lsp", get(lsp::connect))
        .route("/articles/{slug}/library", get(assets::library))
        .route(
            "/articles/{slug}/library/upload",
            post(assets::upload).layer(DefaultBodyLimit::max(assets::MAX_MEDIA + 65536)),
        )
        .route("/articles/{slug}/library/{id}/add", post(assets::attach))
        .route("/articles/{slug}/library/{id}/delete", post(assets::delete))
        .route("/articles/{slug}/media/{id}/move", post(assets::move_path))
        .route(
            "/articles/{slug}/media/{id}/content",
            post(assets::update_content),
        )
        .route("/articles/{slug}/media/{id}/remove", post(assets::detach))
        .route("/embeds/youtube/{id}", get(youtube_oembed::dimensions))
        .route("/media/builtin.typ", get(handlers::media::builtin))
        .route("/media/{id}", get(handlers::media::media))
        .route("/binaries", get(assets::index))
        .route(
            "/binaries/upload",
            post(assets::upload_global).layer(DefaultBodyLimit::max(assets::MAX_MEDIA + 65536)),
        )
        .route("/binaries/bulk-move", post(assets::bulk_move_global))
        .route("/binaries/bulk-delete", post(assets::bulk_delete_global))
        .route("/binaries/move-folder", post(assets::move_folder_global))
        .route("/binaries/{id}/rename", post(assets::rename_global))
        .route("/binaries/{id}/delete", post(assets::delete_global))
        .route("/sync", post(handlers::articles::retry_sync))
        .route("/auth/keys", get(auth::keys))
        .route("/auth/keys/{id}/remove", post(auth::remove_key))
        .route("/auth/logout", post(auth::logout))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            auth::require_session,
        ))
        .merge(auth::routes())
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            secure_request,
        ))
        .merge(mcp::routes())
        .with_state(state);
    let listener = tokio::net::TcpListener::bind((address.as_str(), backend_port)).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn secure_request(State(state): AppState, request: Request, next: Next) -> Response {
    if request.method() == Method::OPTIONS {
        return (
            StatusCode::FORBIDDEN,
            "Cross-origin requests are not allowed",
        )
            .into_response();
    }
    if (request.method() == Method::POST || request.headers().contains_key(header::UPGRADE))
        && request
            .headers()
            .get(header::ORIGIN)
            .and_then(|origin| origin.to_str().ok())
            != Some(state.origin.as_str())
    {
        return (StatusCode::FORBIDDEN, "Invalid request origin").into_response();
    }
    let mut response = next.run(request).await;
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; script-src 'self'; connect-src 'self'; style-src 'unsafe-inline'; img-src 'self'; frame-src 'self' about: https:; form-action 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'",
        ),
    ] {
        response.headers_mut().insert(name, value.parse().unwrap());
    }
    response.headers_mut().insert(
        header::HeaderName::from_static("permissions-policy"),
        header::HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    response
}
