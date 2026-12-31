use anyhow::{Result, ensure};
use axum::http::{HeaderMap, header};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const MIN_TOKEN_LEN: usize = 32;

/// SHA-256 digest of the configured MCP Bearer token.
/// Storing only the fixed-length hash avoids holding the raw secret in memory
/// and eliminates length side channels during constant-time comparison.
pub struct McpToken([u8; 32]);

impl McpToken {
    pub fn from_env() -> Result<Option<Self>> {
        let Some(raw) = std::env::var("CMS_MCP_TOKEN").ok() else {
            return Ok(None);
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        Self::parse(trimmed).map(Some)
    }

    pub fn parse(raw: &str) -> Result<Self> {
        ensure!(
            raw.len() >= MIN_TOKEN_LEN && raw.bytes().all(|b| b.is_ascii_graphic()),
            "CMS_MCP_TOKEN must be at least {MIN_TOKEN_LEN} printable ASCII bytes"
        );
        Ok(Self(Sha256::digest(raw.as_bytes()).into()))
    }

    pub fn verify(&self, headers: &HeaderMap) -> bool {
        let Some(value) = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        else {
            return false;
        };
        let Some(token) = value.strip_prefix("Bearer ") else {
            return false;
        };
        let candidate: [u8; 32] = Sha256::digest(token.as_bytes()).into();
        bool::from(candidate.ct_eq(&self.0))
    }
}

/// Per MCP Streamable HTTP security guidelines, reject browser requests whose
/// `Origin` header does not match the CMS origin (blocks DNS rebinding / CSRF).
pub fn origin_allowed(headers: &HeaderMap, allowed_origin: &str) -> bool {
    match headers.get(header::ORIGIN) {
        None => true,
        Some(value) => value.to_str().ok() == Some(allowed_origin),
    }
}
