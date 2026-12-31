use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use webauthn_rs::prelude::{PublicKeyCredential, RegisterPublicKeyCredential};

use crate::{AppState, WebError, WebResult};

use super::denied;
use crate::auth::{
    Ceremony, Mode, Registration,
    session::{session, take_flow},
    store::Key,
};

#[derive(Deserialize)]
pub(in crate::auth) struct RegisterRequest {
    label: Option<String>,
}

pub(in crate::auth) async fn register_start(
    State(app): AppState,
    headers: HeaderMap,
    Json(input): Json<RegisterRequest>,
) -> WebResult {
    let auth = &app.auth;
    let mut data = auth.data.lock().unwrap();
    let registration = if let Some(mode) = auth.enrollment_mode(&data.saved, &headers) {
        Registration::Enrollment(mode)
    } else if data.saved.keys.is_empty() && auth.can_enroll_locally(&headers) {
        Registration::Local
    } else {
        let label = input
            .label
            .map(|label| label.trim().to_owned())
            .filter(|label| !label.is_empty());
        if label
            .as_ref()
            .is_some_and(|label| label.chars().count() > 80)
        {
            return Err(crate::bad("パスキー名は80文字までです。"));
        }
        Registration::Add(
            session(&data.saved, &headers, true).ok_or_else(denied)?,
            label,
        )
    };
    let excluded = data
        .saved
        .keys
        .iter()
        .map(|key| key.credential.cred_id().clone())
        .collect();
    let (options, challenge) = auth
        .webauthn
        .start_passkey_registration(data.saved.account_id, "admin", "Blog CMS", Some(excluded))
        .map_err(anyhow::Error::from)?;
    auth.start(
        &mut data,
        &headers,
        Ceremony::Register(challenge, registration),
        options,
    )
}

pub(in crate::auth) async fn register_finish(
    State(app): AppState,
    headers: HeaderMap,
    Json(input): Json<RegisterPublicKeyCredential>,
) -> WebResult {
    let auth = &app.auth;
    let mut data = auth.data.lock().unwrap();
    let Some(Ceremony::Register(challenge, registration)) = take_flow(&mut data, &headers) else {
        return Err(denied());
    };
    let mut saved = data.saved.clone();
    match &registration {
        Registration::Local if saved.keys.is_empty() && auth.can_enroll_locally(&headers) => {}
        Registration::Add(id, _) if session(&saved, &headers, true) == Some(*id) => {}
        Registration::Enrollment(mode) if auth.enrollment_mode(&saved, &headers) == Some(*mode) => {
            saved
                .used_enrollments
                .insert(auth.enrollment.as_ref().unwrap().fingerprint.clone());
            if *mode == Mode::Recovery {
                saved.keys.clear();
                saved.sessions.clear();
            }
        }
        _ => return Err(denied()),
    }
    let credential = auth
        .webauthn
        .finish_passkey_registration(&input, &challenge)
        .map_err(|_| denied())?;
    if data
        .saved
        .keys
        .iter()
        .any(|old| old.credential.cred_id() == credential.cred_id())
    {
        return Err(WebError(
            StatusCode::CONFLICT,
            "このパスキーは登録済みです。".into(),
        ));
    }
    let mut key = Key::new(credential);
    key.label = match &registration {
        Registration::Add(_, label) => label.clone(),
        Registration::Enrollment(Mode::Recovery) => Some("復旧時に登録したパスキー".into()),
        _ => Some("最初に登録したパスキー".into()),
    };
    saved.keys.push(key);
    if matches!(registration, Registration::Enrollment(Mode::Recovery)) {
        data.flows.clear();
    }
    auth.sign_in(&mut data, saved, &headers)
}

pub(in crate::auth) async fn login_start(State(app): AppState, headers: HeaderMap) -> WebResult {
    let auth = &app.auth;
    let mut data = auth.data.lock().unwrap();
    if data.saved.keys.is_empty() {
        return Err(denied());
    }
    let keys: Vec<_> = data
        .saved
        .keys
        .iter()
        .map(|key| key.credential.clone())
        .collect();
    let (options, challenge) = auth
        .webauthn
        .start_passkey_authentication(&keys)
        .map_err(anyhow::Error::from)?;
    auth.start(&mut data, &headers, Ceremony::SignIn(challenge), options)
}

pub(in crate::auth) async fn login_finish(
    State(app): AppState,
    headers: HeaderMap,
    Json(input): Json<PublicKeyCredential>,
) -> WebResult {
    let auth = &app.auth;
    let mut data = auth.data.lock().unwrap();
    let Some(Ceremony::SignIn(challenge)) = take_flow(&mut data, &headers) else {
        return Err(denied());
    };
    let result = auth
        .webauthn
        .finish_passkey_authentication(&input, &challenge)
        .map_err(|_| denied())?;
    let mut saved = data.saved.clone();
    saved
        .keys
        .iter_mut()
        .find_map(|key| key.credential.update_credential(&result))
        .ok_or_else(denied)?;
    auth.sign_in(&mut data, saved, &headers)
}
