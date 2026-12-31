use std::{sync::LazyLock, time::Duration};

use axum::{Json, extract::Path, http::StatusCode};
use moka::future::Cache;
use reqwest::{Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

#[derive(Clone, Deserialize, Serialize)]
pub struct Dimensions {
    width: u32,
    height: u32,
}

static DIMENSIONS: LazyLock<Cache<String, Dimensions>> = LazyLock::new(|| {
    Cache::builder()
        .max_capacity(4096)
        .time_to_live(Duration::from_hours(12))
        .build()
});

static CLIENT: LazyLock<Result<Client, reqwest::Error>> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()
});

static REQUESTS: Semaphore = Semaphore::const_new(8);

pub fn valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub async fn dimensions(Path(id): Path<String>) -> Result<Json<Dimensions>, StatusCode> {
    if !valid_video_id(&id) {
        return Err(StatusCode::NOT_FOUND);
    }
    let canonical = format!("https://www.youtube.com/watch?v={id}");
    DIMENSIONS
        .try_get_with(id, async move {
            let client = CLIENT.as_ref().map_err(|_| StatusCode::BAD_GATEWAY)?;
            let _permit = REQUESTS
                .try_acquire()
                .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
            let response = client
                .get("https://www.youtube.com/oembed")
                .query(&[("url", canonical.as_str()), ("format", "json")])
                .send()
                .await
                .map_err(|_| StatusCode::BAD_GATEWAY)?;
            if !response.status().is_success() {
                return Err(StatusCode::BAD_GATEWAY);
            }
            let dimensions = response
                .json::<Dimensions>()
                .await
                .map_err(|_| StatusCode::BAD_GATEWAY)?;
            if !(1..=8192).contains(&dimensions.width) || !(1..=8192).contains(&dimensions.height) {
                return Err(StatusCode::BAD_GATEWAY);
            }
            Ok(dimensions)
        })
        .await
        .map(Json)
        .map_err(|status| *status)
}
