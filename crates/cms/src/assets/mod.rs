mod gc;
mod graph;
mod page;
mod paths;
mod storage;

use axum::{
    Form, Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    AppState, WebResult, bad, current, load, missing,
    store::{DRAFTS, Media, Store},
    sync, views,
};

pub use gc::gc;
pub use page::{
    bulk_delete_global, bulk_move_global, delete_global, index, move_folder_global, rename_global,
    upload_global,
};
pub use paths::{content_type, valid_id, valid_path};
pub use storage::{deletion_pending, initialize};

use gc::delete_unused;
use graph::asset;
use page::visible_items;
use paths::{conflict, validated_path};
use storage::{mark_superseded, persist_binary};

// The upload handler buffers each file in memory. Match Typst's 24 MiB read
// budget so a single upload can fit within one render.
pub const MAX_MEDIA: usize = 24 * 1024 * 1024;

#[derive(Deserialize)]
pub struct Assignment {
    revision: String,
    #[serde(default)]
    path: String,
}

#[derive(Deserialize)]
pub struct FileContent {
    revision: String,
    content: String,
}

pub async fn library(State(app): AppState, Path(slug): Path<String>) -> WebResult {
    let _guard = app.write.lock().await;
    let store = &app.store;
    let article = load(store, &slug)?;
    let items = visible_items(store)?;
    Ok(Json(serde_json::json!({
        "files": views::files(&article.metadata.media),
        "items": items.into_iter().map(|item| serde_json::json!({
            "binary": views::file(&item.binary), "articles": item.articles
        })).collect::<Vec<_>>()
    }))
    .into_response())
}

pub async fn delete(State(app): AppState, Path((slug, id)): Path<(String, String)>) -> WebResult {
    let _guard = app.write.lock().await;
    load(&app.store, &slug)?;
    Ok(delete_unused(&app.store, &id)?.into_response())
}

pub(super) async fn receive_upload(
    mut form: Multipart,
) -> Result<(String, Vec<u8>), crate::WebError> {
    let part = form
        .next_field()
        .await
        .map_err(|_| bad("ファイルを読み込めませんでした。"))?
        .ok_or_else(|| bad("ファイルを選択してください。"))?;
    if part.name() != Some("file") {
        return Err(bad("ファイルを選択してください。"));
    }
    let name = part
        .file_name()
        .unwrap_or_default()
        .split(['/', '\\'])
        .next_back()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let bytes = part
        .bytes()
        .await
        .map_err(|_| bad("ファイルは24 MiBまでです。"))?;
    if name.is_empty()
        || name.chars().any(char::is_control)
        || name.len() > 255
        || bytes.is_empty()
        || bytes.len() > MAX_MEDIA
    {
        return Err(bad(
            "有効な名前のファイルを選択してください。上限は24 MiBです。",
        ));
    }
    if form
        .next_field()
        .await
        .map_err(|_| bad("ファイルを読み込めませんでした。"))?
        .is_some()
    {
        return Err(bad("一度に追加できるファイルは１件です。"));
    }
    Ok((name, bytes.to_vec()))
}

pub async fn upload(State(app): AppState, Path(slug): Path<String>, form: Multipart) -> WebResult {
    load(&app.store, &slug)?;
    let (name, bytes) = receive_upload(form).await?;
    let _guard = app.write.lock().await;
    let id = persist_binary(&app.store, &name, &bytes)?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "id": id }))).into_response())
}

fn updated(store: &Store, slug: &str, media: &[Media]) -> WebResult {
    let revision = store.draft_version(slug)?.ok_or_else(missing)?;
    let article = load(store, slug)?;
    let status = crate::publication(
        store,
        slug,
        &article,
        sync::indexed_revision(store)?.as_deref(),
    )?
    .label;
    Ok(Json(serde_json::json!({
        "revision": revision,
        "status": status,
        "history": store.history(slug)?,
        "files": views::files(media),
    }))
    .into_response())
}

pub async fn attach(
    State(app): AppState,
    Path((slug, id)): Path<(String, String)>,
    Form(input): Form<Assignment>,
) -> WebResult {
    let _guard = app.write.lock().await;
    let store = &app.store;
    let mut article = current(store, &slug, &input.revision)?;
    if article.metadata.media.iter().any(|item| item.id == id) {
        return Err(conflict("このファイルは既に記事に追加されています。"));
    }
    if article.metadata.media.len() >= 100 {
        return Err(bad("記事に追加できるファイルは100件までです。"));
    }
    if !valid_id(&id) || !store.media_dir().join(&id).is_file() {
        return Err(missing());
    }
    let mut binary = asset(store, &id)?.ok_or_else(missing)?;
    let default_path = binary.suggested_path();
    let path = if input.path.trim().is_empty() {
        &default_path
    } else {
        &input.path
    };
    binary.path = Some(validated_path(path, &article.metadata.media, &id)?);
    article.metadata.media.push(binary);
    store.change(DRAFTS, &slug, Some(&article), "Attach")?;
    updated(store, &slug, &article.metadata.media)
}

pub async fn move_path(
    State(app): AppState,
    Path((slug, id)): Path<(String, String)>,
    Form(input): Form<Assignment>,
) -> WebResult {
    let _guard = app.write.lock().await;
    let store = &app.store;
    let mut article = current(store, &slug, &input.revision)?;
    let path = validated_path(&input.path, &article.metadata.media, &id)?;
    let binary = article
        .metadata
        .media
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(missing)?;
    if binary.virtual_path() != path {
        binary.path = Some(path);
        store.change(DRAFTS, &slug, Some(&article), "Move")?;
    }
    updated(store, &slug, &article.metadata.media)
}

pub async fn detach(
    State(app): AppState,
    Path((slug, id)): Path<(String, String)>,
    Form(input): Form<Assignment>,
) -> WebResult {
    let _guard = app.write.lock().await;
    let store = &app.store;
    let mut article = current(store, &slug, &input.revision)?;
    let before = article.metadata.media.len();
    article.metadata.media.retain(|item| item.id != id);
    if before == article.metadata.media.len() {
        return Err(missing());
    }
    store.change(DRAFTS, &slug, Some(&article), "Detach")?;
    updated(store, &slug, &article.metadata.media)
}

pub async fn update_content(
    State(app): AppState,
    Path((slug, id)): Path<(String, String)>,
    Form(input): Form<FileContent>,
) -> WebResult {
    if !valid_id(&id) {
        return Err(missing());
    }
    let bytes = input.content.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_MEDIA {
        return Err(bad("ファイルの内容は1バイト以上24 MiB以下にしてください。"));
    }
    let _guard = app.write.lock().await;
    let store = &app.store;
    let mut article = current(store, &slug, &input.revision)?;
    let Some(entry) = article.metadata.media.iter_mut().find(|item| item.id == id) else {
        return Err(missing());
    };
    let name = entry.name.clone();
    let new_id = persist_binary(store, &name, bytes)?;
    if new_id != id {
        mark_superseded(store, &id)?;
    }
    entry.id = new_id.clone();
    store.change(DRAFTS, &slug, Some(&article), "Save")?;
    if let Err(error) = gc(store) {
        eprintln!("CMS binary GC failed: {error:#}");
    }
    let revision = store.draft_version(&slug)?.ok_or_else(missing)?;
    let published = crate::publication(
        store,
        &slug,
        &article,
        sync::indexed_revision(store)?.as_deref(),
    )?;
    Ok(Json(serde_json::json!({
        "id": new_id,
        "revision": revision,
        "status": published.label,
        "history": store.history(&slug)?,
        "files": views::files(&article.metadata.media),
    }))
    .into_response())
}
