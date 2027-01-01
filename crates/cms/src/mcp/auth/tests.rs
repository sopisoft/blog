use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use aws_lc_rs::{
    encoding::AsDer,
    rsa::{KeyPair, KeySize},
    signature::KeyPair as _,
};
use axum::{
    Json, Router,
    http::{HeaderMap, HeaderValue, header},
    routing::get,
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::Serialize;
use serde_json::{Value, json};

use super::{CloudflareAccessAuth, McpAuth, McpToken, cloudflare::CF_JWT_HEADER};

const TEST_ISSUER: &str = "https://example-team.cloudflareaccess.com";
const TEST_AUD: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const TEST_USER: &str = "owner@example.com";
const TEST_TOKEN: &str = "0123456789abcdef0123456789abcdef";

struct TestKey {
    kid: String,
    encoding_key: EncodingKey,
    jwk: Value,
}

impl TestKey {
    fn generate(kid: &str) -> Self {
        let pair = KeyPair::generate(KeySize::Rsa2048).unwrap();
        let der = pair.as_der().unwrap();
        let pem = format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            STANDARD.encode(der.as_ref()),
        );
        let public = pair.public_key();
        let n = URL_SAFE_NO_PAD.encode(public.modulus().big_endian_without_leading_zero());
        let e = URL_SAFE_NO_PAD.encode(public.exponent().big_endian_without_leading_zero());
        Self {
            kid: kid.to_owned(),
            encoding_key: EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap(),
            jwk: json!({
                "kid": kid, "kty": "RSA", "alg": "RS256", "use": "sig", "n": n, "e": e,
            }),
        }
    }

    fn sign(&self, claims: &TestClaims) -> String {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(self.kid.clone());
        encode(&header, claims, &self.encoding_key).unwrap()
    }
}

#[derive(Serialize)]
struct TestClaims {
    iss: String,
    aud: Vec<String>,
    exp: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn valid_claims() -> TestClaims {
    TestClaims {
        iss: TEST_ISSUER.into(),
        aud: vec![TEST_AUD.into()],
        exp: now_secs() + 300,
        email: Some(TEST_USER.into()),
    }
}

async fn start_jwks_server(keys: Vec<Value>) -> String {
    let payload = Arc::new(json!({ "keys": keys }));
    let app = Router::new().route(
        "/cdn-cgi/access/certs",
        get(move || {
            let payload = Arc::clone(&payload);
            async move { Json((*payload).clone()) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}/cdn-cgi/access/certs")
}

fn cf_headers(jwt: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(CF_JWT_HEADER, HeaderValue::from_str(jwt).unwrap());
    headers
}

#[test]
fn validates_cloudflare_config() {
    assert!(CloudflareAccessAuth::new("example.cloudflareaccess.com", TEST_AUD, TEST_USER).is_ok());
    assert!(
        CloudflareAccessAuth::new("https://example.cloudflareaccess.com/", TEST_AUD, TEST_USER)
            .is_ok()
    );
    assert!(
        CloudflareAccessAuth::new("http://example.cloudflareaccess.com", TEST_AUD, TEST_USER)
            .is_err()
    );
    assert!(
        CloudflareAccessAuth::new(
            "https://example.cloudflareaccess.com/path",
            TEST_AUD,
            TEST_USER
        )
        .is_err()
    );
    assert!(CloudflareAccessAuth::new("example.cloudflareaccess.com", "", TEST_USER).is_err());
    assert!(CloudflareAccessAuth::new("example.cloudflareaccess.com", TEST_AUD, "").is_err());
    assert!(
        CloudflareAccessAuth::new("example.cloudflareaccess.com", TEST_AUD, "not-an-email")
            .is_err()
    );
}

#[tokio::test]
async fn verifies_cloudflare_jwt_signature_and_claims() {
    let key = TestKey::generate("kid-1");
    let other_key = TestKey::generate("kid-1");
    let certs_url = start_jwks_server(vec![key.jwk.clone()]).await;
    let cf = CloudflareAccessAuth::with_certs_url(
        TEST_ISSUER,
        certs_url,
        TEST_AUD,
        [TEST_USER.to_owned()],
    )
    .unwrap();
    let auth = McpAuth::combine(None, Some(cf)).unwrap();

    assert!(auth.verify(&cf_headers(&key.sign(&valid_claims()))).await);

    let mut upper_email = valid_claims();
    upper_email.email = Some("OWNER@EXAMPLE.COM".into());
    assert!(auth.verify(&cf_headers(&key.sign(&upper_email))).await);

    assert!(!auth.verify(&HeaderMap::new()).await);
    assert!(
        !auth
            .verify(&cf_headers(&other_key.sign(&valid_claims())))
            .await
    );

    let mut bad_iss = valid_claims();
    bad_iss.iss = "https://other.cloudflareaccess.com".into();
    assert!(!auth.verify(&cf_headers(&key.sign(&bad_iss))).await);

    let mut bad_aud = valid_claims();
    bad_aud.aud = vec!["wrong-aud".into()];
    assert!(!auth.verify(&cf_headers(&key.sign(&bad_aud))).await);

    let mut expired = valid_claims();
    expired.exp = now_secs().saturating_sub(120);
    assert!(!auth.verify(&cf_headers(&key.sign(&expired))).await);

    let mut stranger = valid_claims();
    stranger.email = Some("stranger@example.com".into());
    assert!(!auth.verify(&cf_headers(&key.sign(&stranger))).await);

    let mut no_email = valid_claims();
    no_email.email = None;
    assert!(!auth.verify(&cf_headers(&key.sign(&no_email))).await);

    let hs256 = encode(
        &Header::new(Algorithm::HS256),
        &valid_claims(),
        &EncodingKey::from_secret(b"secret").unwrap(),
    )
    .unwrap();
    assert!(!auth.verify(&cf_headers(&hs256)).await);
}

#[tokio::test]
async fn accepts_either_bearer_token_or_cloudflare_jwt() {
    let key = TestKey::generate("kid-dual");
    let certs_url = start_jwks_server(vec![key.jwk.clone()]).await;
    let cf = CloudflareAccessAuth::with_certs_url(
        TEST_ISSUER,
        certs_url,
        TEST_AUD,
        [TEST_USER.to_owned()],
    )
    .unwrap();
    let token = McpToken::parse(TEST_TOKEN).unwrap();
    let auth = McpAuth::combine(Some(token), Some(cf)).unwrap();

    let mut bearer = HeaderMap::new();
    bearer.insert(
        header::AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {TEST_TOKEN}")).unwrap(),
    );
    assert!(auth.verify(&bearer).await);
    assert!(auth.verify(&cf_headers(&key.sign(&valid_claims()))).await);
    assert!(!auth.verify(&HeaderMap::new()).await);
}
