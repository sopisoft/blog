use std::fs;

use axum::{
    extract::{Path, State},
    http::header,
    response::IntoResponse,
};

use crate::{AppState, WebResult, assets, missing};

pub async fn media(State(state): AppState, Path(id): Path<String>) -> WebResult {
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(missing());
    }
    if assets::deletion_pending(&state.store, &id)? {
        return Err(missing());
    }
    let bytes = fs::read(state.store.media_dir().join(id)).map_err(|_| missing())?;
    let mime = assets::content_type(&bytes);
    let disposition = if mime.starts_with("image/") {
        "inline"
    } else {
        "attachment"
    };
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    )
        .into_response())
}

pub async fn builtin() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        crate::render::BUILTIN_SOURCE,
    )
}
