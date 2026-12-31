mod webauthn;

use std::time::Duration;

use axum::{
    Json,
    extract::{Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use webauthn_rs::prelude::Uuid;

use crate::{AppState, WebError, WebResult};

use super::{
    Mode, SESSION,
    session::{cookie, session, session_key},
};

pub(super) use webauthn::{login_finish, login_start, register_finish, register_start};

fn safe_destination(path: &str) -> &str {
    if matches!(path, "/" | "/articles" | "/auth/keys")
        || path
            .strip_prefix("/articles/")
            .is_some_and(crate::valid_slug)
    {
        path
    } else {
        "/"
    }
}

pub(super) fn login_url(path: &str, reauth: bool) -> String {
    format!("/auth?next={}&reauth={reauth}", safe_destination(path))
}

#[derive(Default, Deserialize)]
pub(super) struct LoginQuery {
    #[serde(default)]
    next: String,
    #[serde(default)]
    reauth: bool,
}

pub(super) async fn login(
    State(app): AppState,
    headers: HeaderMap,
    Query(query): Query<LoginQuery>,
) -> Response {
    let auth = &app.auth;
    let data = auth.data.lock().unwrap();
    let next = safe_destination(&query.next);
    let enrollment = auth.enrollment_mode(&data.saved, &headers);
    let pending_enrollment = auth.enrollment_available(&data.saved);
    if enrollment != Some(Mode::Recovery) && session(&data.saved, &headers, query.reauth).is_some()
    {
        return Redirect::to(next).into_response();
    }
    let (title, mode, label, needs_secret) = if enrollment == Some(Mode::Recovery) {
        ("管理者の復旧", "register", "新しいパスキーを登録", false)
    } else if pending_enrollment == Some(Mode::Recovery) {
        ("管理者の復旧", "register", "新しいパスキーを登録", true)
    } else if !data.saved.keys.is_empty() {
        ("ログイン", "login", "パスキーでログイン", false)
    } else if enrollment == Some(Mode::Setup) || auth.can_enroll_locally(&headers) {
        ("管理者の初期設定", "register", "パスキーを登録", false)
    } else if pending_enrollment == Some(Mode::Setup) {
        ("管理者の初期設定", "register", "パスキーを登録", true)
    } else {
        return Json(serde_json::json!({
            "kind":"auth","title":"管理者の初期設定が必要です"
        }))
        .into_response();
    };
    Json(serde_json::json!({
        "kind":"auth","title":title,"mode":mode,"label":label,"next":next,
        "needsSecret":needs_secret
    }))
    .into_response()
}

pub async fn keys(State(app): AppState, headers: HeaderMap) -> Response {
    let data = app.auth.data.lock().unwrap();
    if session(&data.saved, &headers, true).is_none() {
        return Redirect::to(&login_url("/auth/keys", true)).into_response();
    }
    let keys: Vec<_> = data
        .saved
        .keys
        .iter()
        .enumerate()
        .map(|(index, key)| {
            serde_json::json!({
                "id": key.id,
                "label": key.label.clone().unwrap_or_else(|| format!("パスキー {}", index + 1))
            })
        })
        .collect();
    Json(serde_json::json!({
        "kind":"auth","title":"パスキー","mode":"register","label":"パスキーを追加",
        "next":"/auth/keys","keys":keys
    }))
    .into_response()
}

pub async fn remove_key(
    State(app): AppState,
    headers: HeaderMap,
    RoutePath(id): RoutePath<Uuid>,
) -> WebResult {
    let auth = &app.auth;
    let mut data = auth.data.lock().unwrap();
    if session(&data.saved, &headers, true).is_none() {
        return Ok(Redirect::to(&login_url("/auth/keys", true)).into_response());
    }
    if data.saved.keys.len() <= 1 {
        return Err(WebError(
            StatusCode::CONFLICT,
            "最後のパスキーは削除できません。".into(),
        ));
    }
    let mut saved = data.saved.clone();
    saved.keys.retain(|key| key.id != id);
    if saved.keys.len() == data.saved.keys.len() {
        return Err(crate::missing());
    }
    // Reconfirm the remaining credentials before making other changes.
    saved.sessions.clear();
    auth.write(&mut data, saved)?;
    data.flows.clear();
    Ok(Redirect::to(&login_url("/auth/keys", true)).into_response())
}

pub async fn logout(State(app): AppState, headers: HeaderMap) -> WebResult {
    let auth = &app.auth;
    if let Some(id) = cookie(&headers, SESSION) {
        let mut data = auth.data.lock().unwrap();
        let mut saved = data.saved.clone();
        saved.sessions.remove(&session_key(id));
        auth.write(&mut data, saved)?;
    }
    Ok((
        [(header::SET_COOKIE, auth.cookie(SESSION, "", Duration::ZERO))],
        Redirect::to("/auth"),
    )
        .into_response())
}

pub(super) fn denied() -> WebError {
    WebError(
        StatusCode::UNAUTHORIZED,
        "パスキー認証が完了しませんでした。画面を開き直してください。".into(),
    )
}
