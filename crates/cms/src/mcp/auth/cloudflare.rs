use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use axum::http::HeaderMap;
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation, decode, decode_header,
    jwk::{Jwk, JwkSet},
};
use serde::Deserialize;
use tokio::sync::RwLock;
use url::Url;

pub const CF_JWT_HEADER: &str = "cf-access-jwt-assertion";

const JWKS_CACHE_TTL: Duration = Duration::from_secs(3600);
const JWKS_REFRESH_COOLDOWN: Duration = Duration::from_secs(30);
const HTTP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

enum CacheLookup<'a> {
    Hit(&'a Jwk),
    Cooldown,
    Refresh,
}

struct CachedJwks {
    keys: JwkSet,
    fetched_at: Instant,
}

impl CachedJwks {
    fn lookup(&self, kid: &str) -> CacheLookup<'_> {
        let age = self.fetched_at.elapsed();
        if age >= JWKS_CACHE_TTL {
            return CacheLookup::Refresh;
        }
        if let Some(jwk) = self.keys.find(kid) {
            return CacheLookup::Hit(jwk);
        }
        if age < JWKS_REFRESH_COOLDOWN {
            CacheLookup::Cooldown
        } else {
            CacheLookup::Refresh
        }
    }
}

#[derive(Deserialize)]
struct AccessClaims {
    email: Option<String>,
}

/// Verifies `Cf-Access-Jwt-Assertion` JWTs issued by Cloudflare Access
/// against the team's JWKS endpoint, issuer, audience, expiration, and allowed users.
pub struct CloudflareAccessAuth {
    issuer: String,
    certs_url: String,
    audience: String,
    allowed_users: HashSet<String>,
    http: reqwest::Client,
    cache: RwLock<Option<CachedJwks>>,
}

impl CloudflareAccessAuth {
    pub fn from_env() -> Result<Option<Self>> {
        let team_domain = non_empty_env("CMS_MCP_CF_TEAM_DOMAIN");
        let audience = non_empty_env("CMS_MCP_CF_AUD");
        let allowed_users = non_empty_env("CMS_MCP_CF_ALLOWED_USERS");

        match (team_domain, audience, allowed_users) {
            (None, None, None) => Ok(None),
            (Some(team_domain), Some(audience), Some(allowed_users)) => {
                Self::new(&team_domain, &audience, &allowed_users).map(Some)
            }
            _ => bail!(
                "CMS_MCP_CF_TEAM_DOMAIN, CMS_MCP_CF_AUD, and CMS_MCP_CF_ALLOWED_USERS must all be set together"
            ),
        }
    }

    pub fn new(team_domain: &str, audience: &str, allowed_users: &str) -> Result<Self> {
        let issuer = normalize_team_domain(team_domain)?;
        let certs_url = format!("{issuer}/cdn-cgi/access/certs");
        let audience = audience.trim().to_owned();
        ensure!(!audience.is_empty(), "CMS_MCP_CF_AUD must not be empty");
        let allowed_users = parse_allowed_users(allowed_users)?;
        Self::build(issuer, certs_url, audience, allowed_users)
    }

    #[cfg(test)]
    pub fn with_certs_url(
        issuer: impl Into<String>,
        certs_url: impl Into<String>,
        audience: impl Into<String>,
        allowed_users: impl IntoIterator<Item = String>,
    ) -> Result<Self> {
        let allowed = allowed_users
            .into_iter()
            .map(|u| u.trim().to_ascii_lowercase())
            .collect();
        Self::build(issuer.into(), certs_url.into(), audience.into(), allowed)
    }

    fn build(
        issuer: String,
        certs_url: String,
        audience: String,
        allowed_users: HashSet<String>,
    ) -> Result<Self> {
        let http = reqwest::Client::builder()
            .connect_timeout(HTTP_CONNECT_TIMEOUT)
            .timeout(HTTP_REQUEST_TIMEOUT)
            .build()
            .context("failed to build HTTP client for Cloudflare Access JWKS")?;
        Ok(Self {
            issuer,
            certs_url,
            audience,
            allowed_users,
            http,
            cache: RwLock::new(None),
        })
    }

    pub async fn verify(&self, headers: &HeaderMap) -> bool {
        let Some(token) = headers
            .get(CF_JWT_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
        else {
            return false;
        };

        let Ok(header) = decode_header(token) else {
            return false;
        };
        if header.alg != Algorithm::RS256 {
            return false;
        }
        let Some(kid) = header.kid.as_deref().filter(|k| !k.is_empty()) else {
            return false;
        };

        let Some(jwk) = self.find_jwk(kid).await else {
            return false;
        };
        let Ok(decoding_key) = DecodingKey::from_jwk(&jwk) else {
            return false;
        };

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);
        validation.validate_exp = true;
        validation.validate_nbf = true;
        validation.leeway = 60;

        let Ok(data) = decode::<AccessClaims>(token, &decoding_key, &validation) else {
            return false;
        };

        data.claims
            .email
            .as_deref()
            .map(|email| email.trim().to_ascii_lowercase())
            .is_some_and(|email| self.allowed_users.contains(&email))
    }

    async fn find_jwk(&self, kid: &str) -> Option<Jwk> {
        if let Some(cached) = self.cache.read().await.as_ref() {
            match cached.lookup(kid) {
                CacheLookup::Hit(jwk) => return Some(jwk.clone()),
                CacheLookup::Cooldown => return None,
                CacheLookup::Refresh => {}
            }
        }

        let mut guard = self.cache.write().await;
        if let Some(cached) = guard.as_ref() {
            match cached.lookup(kid) {
                CacheLookup::Hit(jwk) => return Some(jwk.clone()),
                CacheLookup::Cooldown => return None,
                CacheLookup::Refresh => {}
            }
        }

        let keys = self.fetch_jwks().await.ok()?;
        let found = keys.find(kid).cloned();
        *guard = Some(CachedJwks {
            keys,
            fetched_at: Instant::now(),
        });
        found
    }

    async fn fetch_jwks(&self) -> Result<JwkSet> {
        self.http
            .get(&self.certs_url)
            .send()
            .await
            .context("failed to fetch Cloudflare Access JWKS")?
            .error_for_status()
            .context("Cloudflare Access JWKS endpoint returned error status")?
            .json::<JwkSet>()
            .await
            .context("failed to parse Cloudflare Access JWKS")
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn normalize_team_domain(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    ensure!(
        !trimmed.is_empty(),
        "CMS_MCP_CF_TEAM_DOMAIN must not be empty"
    );
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&with_scheme).context("invalid CMS_MCP_CF_TEAM_DOMAIN URL")?;
    ensure!(
        url.scheme() == "https",
        "CMS_MCP_CF_TEAM_DOMAIN must use https"
    );
    ensure!(
        url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/",
        "CMS_MCP_CF_TEAM_DOMAIN must be an origin without path, query, or credentials"
    );
    Ok(url.origin().ascii_serialization())
}

fn parse_allowed_users(raw: &str) -> Result<HashSet<String>> {
    let users: HashSet<String> = raw
        .split(',')
        .map(|entry| entry.trim().to_ascii_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect();
    ensure!(
        !users.is_empty(),
        "CMS_MCP_CF_ALLOWED_USERS must contain at least one email"
    );
    ensure!(
        users.iter().all(|user| user.contains('@')),
        "CMS_MCP_CF_ALLOWED_USERS entries must be valid email addresses"
    );
    Ok(users)
}
