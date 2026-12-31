use std::{sync::Arc, time::Instant};

use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use webauthn_rs::prelude::Uuid;

use crate::{App, AppState};

use super::{
    Ceremony, FLOW, FLOW_AGE, SESSION, StateData, handlers,
    store::{Saved, digest, now},
};

pub(super) fn cookie(headers: &HeaderMap, key: &str) -> Option<Uuid> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == key).then(|| value.parse().ok()).flatten())
}

pub(super) fn session_key(id: Uuid) -> String {
    digest(id.as_bytes())
}

pub(super) fn session(saved: &Saved, headers: &HeaderMap, recent: bool) -> Option<Uuid> {
    let id = cookie(headers, SESSION)?;
    let session = saved.sessions.get(&session_key(id))?;
    let now = now();
    (session.expires_at > now
        && (!recent || now.saturating_sub(session.verified_at) < FLOW_AGE.as_secs()))
    .then_some(id)
}

pub(super) fn take_flow(data: &mut StateData, headers: &HeaderMap) -> Option<Ceremony> {
    let (expiry, ceremony) = data.flows.remove(&cookie(headers, FLOW)?)?;
    (expiry > Instant::now()).then_some(ceremony)
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/auth", get(handlers::login))
        .route("/auth/register/start", post(handlers::register_start))
        .route("/auth/register/finish", post(handlers::register_finish))
        .route("/auth/login/start", post(handlers::login_start))
        .route("/auth/login/finish", post(handlers::login_finish))
}

pub async fn require_session(State(app): AppState, request: Request, next: Next) -> Response {
    let authenticated = session(
        &app.auth.data.lock().unwrap().saved,
        request.headers(),
        false,
    )
    .is_some();
    if authenticated {
        next.run(request).await
    } else if request.method().is_safe() {
        Redirect::to(&handlers::login_url(request.uri().path(), false)).into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}
