mod handlers;
mod session;
mod store;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use webauthn_rs::prelude::{
    PasskeyAuthentication, PasskeyRegistration, Url, Uuid, Webauthn, WebauthnBuilder,
};

use crate::{WebError, WebResult};

pub use handlers::{keys, logout, remove_key};
pub use session::{require_session, routes};

use session::{cookie, session_key};
use store::{AuthFile, Saved, Session, digest, now};

pub(super) const SESSION: &str = "blog_cms_session";
pub(super) const FLOW: &str = "blog_cms_webauthn";
const SESSION_AGE: Duration = Duration::from_secs(8 * 60 * 60);
pub(super) const FLOW_AGE: Duration = Duration::from_secs(300);
const ENROLLMENT_AGE: Duration = Duration::from_secs(15 * 60);
const ENROLLMENT_HEADER: &str = "x-cms-enrollment";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Setup,
    Recovery,
}

pub(super) struct Enrollment {
    pub(super) mode: Mode,
    secret_digest: [u8; 32],
    pub(super) fingerprint: String,
    expires: Instant,
}

pub(super) enum Registration {
    Local,
    Enrollment(Mode),
    Add(Uuid, Option<String>),
}

pub(super) enum Ceremony {
    Register(PasskeyRegistration, Registration),
    SignIn(PasskeyAuthentication),
}

pub(super) struct StateData {
    pub(super) saved: Saved,
    pub(super) flows: HashMap<Uuid, (Instant, Ceremony)>,
}

pub struct Auth {
    pub(super) webauthn: Webauthn,
    origin: Url,
    pub(super) enrollment: Option<Enrollment>,
    local_enrollment: bool,
    file: AuthFile,
    pub(super) data: Mutex<StateData>,
}

impl Auth {
    pub fn new(origin: &str, loopback: bool, path: PathBuf, legacy: &Path) -> Result<Self> {
        let origin = Url::parse(origin).context("CMS_ORIGIN is invalid")?;
        let host = origin
            .domain()
            .context("CMS_ORIGIN must contain a hostname")?;
        ensure!(
            origin.path() == "/"
                && origin.query().is_none()
                && origin.fragment().is_none()
                && origin.username().is_empty()
                && origin.password().is_none(),
            "CMS_ORIGIN must contain only scheme, hostname and port"
        );
        ensure!(
            origin.scheme() == "https" || (origin.scheme() == "http" && host == "localhost"),
            "CMS_ORIGIN must use HTTPS, or http://localhost for development"
        );
        let mode = match std::env::var("CMS_ENROLLMENT").ok().as_deref() {
            None | Some("" | "closed") => None,
            Some("setup") => Some(Mode::Setup),
            Some("recovery") => Some(Mode::Recovery),
            _ => anyhow::bail!("CMS_ENROLLMENT must be closed, setup or recovery"),
        };
        let enrollment = if let Some(mode) = mode {
            ensure!(
                origin.scheme() == "https",
                "CMS_ENROLLMENT requires an HTTPS origin"
            );
            let secret = std::env::var("CMS_ENROLLMENT_SECRET")
                .context("CMS_ENROLLMENT_SECRET is required")?;
            ensure!(
                secret.len() >= 32 && secret.bytes().all(|byte| byte.is_ascii_graphic()),
                "CMS_ENROLLMENT_SECRET must be at least 32 printable ASCII bytes"
            );
            Some(Enrollment {
                mode,
                secret_digest: Sha256::digest(secret.as_bytes()).into(),
                fingerprint: digest(secret.as_bytes()),
                expires: Instant::now() + ENROLLMENT_AGE,
            })
        } else {
            None
        };
        let webauthn = WebauthnBuilder::new(host, &origin)?
            .rp_name("Blog CMS")
            .build()?;
        let local_enrollment = loopback && origin.scheme() == "http" && host == "localhost";
        let (file, saved) = AuthFile::open(path, &origin.origin().ascii_serialization(), legacy)?;
        Ok(Self {
            webauthn,
            origin,
            enrollment,
            local_enrollment,
            file,
            data: Mutex::new(StateData {
                saved,
                flows: HashMap::new(),
            }),
        })
    }

    pub fn canonical_origin(&self) -> String {
        self.origin.origin().ascii_serialization()
    }

    pub(super) fn can_enroll_locally(&self, headers: &HeaderMap) -> bool {
        self.local_enrollment
            && !headers.contains_key("forwarded")
            && !headers.contains_key("x-forwarded-for")
            && headers
                .get(header::HOST)
                .and_then(|host| host.to_str().ok())
                == self.canonical_origin().strip_prefix("http://")
    }

    pub(super) fn enrollment_available(&self, saved: &Saved) -> Option<Mode> {
        let enrollment = self.enrollment.as_ref()?;
        if enrollment.expires <= Instant::now()
            || saved.used_enrollments.contains(&enrollment.fingerprint)
            || (enrollment.mode == Mode::Setup) != saved.keys.is_empty()
        {
            return None;
        }
        Some(enrollment.mode)
    }

    pub(super) fn enrollment_mode(&self, saved: &Saved, headers: &HeaderMap) -> Option<Mode> {
        let mode = self.enrollment_available(saved)?;
        let enrollment = self.enrollment.as_ref()?;
        let secret = headers.get(ENROLLMENT_HEADER)?;
        let candidate: [u8; 32] = Sha256::digest(secret.as_bytes()).into();
        if !bool::from(candidate.ct_eq(&enrollment.secret_digest)) {
            return None;
        }
        Some(mode)
    }

    pub(super) fn write(&self, data: &mut StateData, saved: Saved) -> Result<(), WebError> {
        self.file.save(&saved)?;
        data.saved = saved;
        Ok(())
    }

    pub(super) fn cookie(&self, name: &str, value: &str, age: Duration) -> String {
        let secure = if self.origin.scheme() == "https" {
            "; Secure"
        } else {
            ""
        };
        format!(
            "{name}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{secure}",
            age.as_secs()
        )
    }

    pub(super) fn start(
        &self,
        data: &mut StateData,
        headers: &HeaderMap,
        ceremony: Ceremony,
        options: impl serde::Serialize,
    ) -> WebResult {
        let now = Instant::now();
        data.flows.retain(|_, (expiry, _)| *expiry > now);
        if let Some(old) = cookie(headers, FLOW) {
            data.flows.remove(&old);
        }
        if data.flows.len() >= 256 {
            return Err(WebError(
                StatusCode::TOO_MANY_REQUESTS,
                "少し待ってから再試行してください。".into(),
            ));
        }
        let id = Uuid::new_v4();
        data.flows.insert(id, (now + FLOW_AGE, ceremony));
        Ok((
            [(
                header::SET_COOKIE,
                self.cookie(FLOW, &id.to_string(), FLOW_AGE),
            )],
            Json(options),
        )
            .into_response())
    }

    pub(super) fn sign_in(
        &self,
        data: &mut StateData,
        mut saved: Saved,
        headers: &HeaderMap,
    ) -> WebResult {
        let now = now();
        saved.sessions.retain(|_, session| session.expires_at > now);
        if let Some(old) = cookie(headers, SESSION) {
            saved.sessions.remove(&session_key(old));
        }
        if saved.sessions.len() >= 64
            && let Some(oldest) = saved
                .sessions
                .iter()
                .min_by_key(|(_, session)| session.expires_at)
                .map(|(id, _)| id.clone())
        {
            saved.sessions.remove(&oldest);
        }
        let id = Uuid::new_v4();
        saved.sessions.insert(
            session_key(id),
            Session {
                verified_at: now,
                expires_at: now + SESSION_AGE.as_secs(),
            },
        );
        self.write(data, saved)?;
        let mut response = StatusCode::NO_CONTENT.into_response();
        for cookie in [
            self.cookie(SESSION, &id.to_string(), SESSION_AGE),
            self.cookie(FLOW, "", Duration::ZERO),
        ] {
            response
                .headers_mut()
                .append(header::SET_COOKIE, cookie.parse().unwrap());
        }
        Ok(response)
    }
}
