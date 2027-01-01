use std::{collections::HashMap, fs};

use axum::{
    Form, Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;

use crate::{
    AppState, WebError, WebResult, bad, missing,
    store::{DRAFTS, PUBLIC, Store},
    views,
};

use super::{
    MAX_MEDIA,
    gc::delete_unused,
    graph::{LibraryAsset, asset, graph, is_latest_visible},
    paths::valid_id,
    storage::{move_binary_folder, persist_binary_in_folder, rename_binary, rename_folder_prefix},
};

#[derive(Deserialize)]
pub struct RenameBinary {
    name: String,
    #[serde(default)]
    folder: Option<String>,
}

#[derive(Deserialize)]
pub struct MoveFolder {
    from: String,
    #[serde(default)]
    to: String,
}

#[derive(Deserialize)]
pub struct BulkMove {
    ids: Vec<String>,
    #[serde(default)]
    folder: String,
}

#[derive(Deserialize)]
pub struct BulkDelete {
    ids: Vec<String>,
}

pub(super) fn visible_items(store: &Store) -> anyhow::Result<Vec<LibraryAsset>> {
    let mut items: Vec<_> = graph(store)?
        .into_values()
        .filter(is_latest_visible)
        .collect();
    items.sort_by(|a, b| {
        a.folder
            .cmp(&b.folder)
            .then_with(|| a.binary.name.cmp(&b.binary.name))
            .then_with(|| a.binary.id.cmp(&b.binary.id))
    });
    Ok(items)
}

fn article_titles(store: &Store) -> anyhow::Result<HashMap<String, String>> {
    let mut titles = HashMap::new();
    for reference in [PUBLIC, DRAFTS] {
        for slug in store.slugs(reference)? {
            if let Some(article) = store.article(reference, &slug)? {
                titles.insert(slug, article.metadata.title);
            }
        }
    }
    Ok(titles)
}

fn normalize_folder(raw: &str) -> Result<String, WebError> {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > 255 || trimmed.chars().any(|c| c.is_control() || c == '\\') {
        return Err(bad("有効なフォルダ名を入力してください。"));
    }
    let mut parts = Vec::new();
    for part in trimmed.split('/') {
        let segment = part.trim();
        if segment.is_empty() || matches!(segment, "." | "..") {
            return Err(bad("フォルダ名に空の階層や . / .. は使えません。"));
        }
        parts.push(segment);
    }
    Ok(parts.join("/"))
}

pub async fn index(State(app): AppState) -> WebResult {
    let _guard = app.write.lock().await;
    let store = &app.store;
    let items = visible_items(store)?;
    let titles = article_titles(store)?;
    let media_dir = store.media_dir();

    let payload: Vec<_> = items
        .into_iter()
        .map(|item| {
            let size = fs::metadata(media_dir.join(&item.binary.id))
                .ok()
                .map(|meta| meta.len());
            let articles: HashMap<_, _> = item
                .articles
                .into_iter()
                .map(|(slug, usage)| {
                    let title = titles.get(&slug).cloned();
                    (
                        slug,
                        serde_json::json!({
                            "title": title,
                            "draft": usage.draft,
                            "published": usage.published,
                            "history": usage.history,
                        }),
                    )
                })
                .collect();
            serde_json::json!({
                "binary": views::file(&item.binary),
                "folder": item.folder,
                "size": size,
                "articles": articles,
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "kind": "binaries",
        "items": payload,
    }))
    .into_response())
}

pub async fn upload_global(State(app): AppState, mut form: Multipart) -> WebResult {
    let mut folder = String::new();
    let mut file: Option<(String, Vec<u8>)> = None;
    while let Some(part) = form
        .next_field()
        .await
        .map_err(|_| bad("ファイルを読み込めませんでした。"))?
    {
        match part.name() {
            Some("folder") => {
                let text = part
                    .text()
                    .await
                    .map_err(|_| bad("フォルダ名を読み込めませんでした。"))?;
                folder = normalize_folder(&text)?;
            }
            Some("file") => {
                if file.is_some() {
                    return Err(bad("一度に追加できるファイルは１件です。"));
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
                file = Some((name, bytes.to_vec()));
            }
            _ => {}
        }
    }
    let Some((name, bytes)) = file else {
        return Err(bad("ファイルを選択してください。"));
    };
    let _guard = app.write.lock().await;
    let id = persist_binary_in_folder(&app.store, &name, &bytes, Some(&folder))?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "id": id, "folder": folder })),
    )
        .into_response())
}

pub async fn rename_global(
    State(app): AppState,
    Path(id): Path<String>,
    Form(input): Form<RenameBinary>,
) -> WebResult {
    if !valid_id(&id) {
        return Err(missing());
    }
    let name = input.name.trim();
    if name.is_empty()
        || name.len() > 255
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\'))
    {
        return Err(bad(
            "有効なファイル名を入力してください（/ と \\ は使えません）。",
        ));
    }
    let folder = match input.folder.as_deref() {
        Some(raw) => Some(normalize_folder(raw)?),
        None => None,
    };
    let _guard = app.write.lock().await;
    let store = &app.store;
    let existing = asset(store, &id)?.ok_or_else(missing)?;
    rename_binary(store, &id, name, &existing.mime)?;
    if let Some(folder) = folder.as_deref() {
        move_binary_folder(store, &id, folder, name, &existing.mime)?;
    }
    Ok(Json(serde_json::json!({ "id": id, "name": name, "folder": folder })).into_response())
}

pub async fn move_folder_global(State(app): AppState, Json(input): Json<MoveFolder>) -> WebResult {
    let from = normalize_folder(&input.from)?;
    if from.is_empty() {
        return Err(bad("移動元のフォルダを指定してください。"));
    }
    let to = normalize_folder(&input.to)?;
    if to == from || to.starts_with(&format!("{from}/")) {
        return Err(bad("フォルダを自分自身や配下へ移動することはできません。"));
    }
    let _guard = app.write.lock().await;
    let moved = rename_folder_prefix(&app.store, &from, &to)?;
    Ok(Json(serde_json::json!({ "moved": moved, "from": from, "to": to })).into_response())
}

pub async fn bulk_move_global(State(app): AppState, Json(input): Json<BulkMove>) -> WebResult {
    let folder = normalize_folder(&input.folder)?;
    if input.ids.is_empty() {
        return Err(bad("移動するファイルを選択してください。"));
    }
    let _guard = app.write.lock().await;
    let store = &app.store;
    let mut moved = 0usize;
    for id in &input.ids {
        if !valid_id(id) {
            continue;
        }
        if let Some(existing) = asset(store, id)? {
            move_binary_folder(store, id, &folder, &existing.name, &existing.mime)?;
            moved += 1;
        }
    }
    Ok(Json(serde_json::json!({ "moved": moved, "folder": folder })).into_response())
}

pub async fn bulk_delete_global(State(app): AppState, Json(input): Json<BulkDelete>) -> WebResult {
    if input.ids.is_empty() {
        return Err(bad("削除するファイルを選択してください。"));
    }
    let _guard = app.write.lock().await;
    let mut deleted = 0usize;
    let mut skipped = 0usize;
    for id in &input.ids {
        match delete_unused(&app.store, id) {
            Ok(_) => deleted += 1,
            Err(_) => skipped += 1,
        }
    }
    Ok(Json(serde_json::json!({ "deleted": deleted, "skipped": skipped })).into_response())
}

pub async fn delete_global(State(app): AppState, Path(id): Path<String>) -> WebResult {
    let _guard = app.write.lock().await;
    Ok(delete_unused(&app.store, &id)?.into_response())
}
