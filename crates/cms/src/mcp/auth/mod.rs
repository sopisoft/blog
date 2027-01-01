mod cloudflare;
mod token;

#[cfg(test)]
mod tests;

use anyhow::Result;
use axum::http::{HeaderMap, header};

pub use cloudflare::CloudflareAccessAuth;
pub use token::McpToken;

/// Combined authentication configuration for `/mcp`.
/// Grants access when either the configured Bearer token or a verified
/// Cloudflare Access JWT matches.
pub struct McpAuth {
    token: Option<McpToken>,
    cloudflare: Option<CloudflareAccessAuth>,
}

impl McpAuth {
    pub fn from_env() -> Result<Option<Self>> {
        let token = McpToken::from_env()?;
        let cloudflare = CloudflareAccessAuth::from_env()?;
        Ok(Self::combine(token, cloudflare))
    }

    pub fn combine(
        token: Option<McpToken>,
        cloudflare: Option<CloudflareAccessAuth>,
    ) -> Option<Self> {
        if token.is_none() && cloudflare.is_none() {
            return None;
        }
        Some(Self { token, cloudflare })
    }

    pub async fn verify(&self, headers: &HeaderMap) -> bool {
        if self.token.as_ref().is_some_and(|t| t.verify(headers)) {
            return true;
        }
        if let Some(cf) = self.cloudflare.as_ref()
            && cf.verify(headers).await
        {
            return true;
        }
        false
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
