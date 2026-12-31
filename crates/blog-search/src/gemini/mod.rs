mod batch;

use std::{env, time::Duration};

use anyhow::{Context, Result, bail};
use moka::future::Cache;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DEFAULT_MODEL: &str = "gemini-embedding-2-preview";
pub const DEFAULT_DIM: usize = 768;
pub(super) const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const MAX_DOC_CHARS: usize = 12_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BatchMode {
    Sync,
    Async,
}

#[derive(Clone)]
pub struct GeminiEmbedder {
    pub(super) http: Client,
    pub(super) api_key: String,
    model: String,
    pub(super) dim: usize,
    max_distance: f64,
    batch_mode: BatchMode,
    query_cache: Cache<String, Vec<f32>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DocumentInput {
    pub slug: String,
    pub content_hash: String,
    pub title: String,
    pub body: String,
}

pub enum BatchPoll {
    Pending,
    Succeeded(Vec<Option<Vec<f32>>>),
    Failed(String),
}

impl GeminiEmbedder {
    pub fn from_env() -> Option<Self> {
        let api_key = env::var("GEMINI_API_KEY").ok()?;
        let api_key = api_key.trim().to_owned();
        if api_key.is_empty() {
            return None;
        }
        let model = env::var("GEMINI_EMBEDDING_MODEL")
            .ok()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_MODEL.to_owned());
        let dim = env::var("GEMINI_EMBEDDING_DIM")
            .ok()
            .and_then(|d| d.parse::<usize>().ok())
            .filter(|&d| (128..=3072).contains(&d))
            .unwrap_or(DEFAULT_DIM);
        let max_distance = env::var("GEMINI_EMBEDDING_MAX_DISTANCE")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|&v| v > 0.0 && v <= 2.0)
            .unwrap_or(crate::vec1::DEFAULT_MAX_DISTANCE);
        let batch_mode = match env::var("GEMINI_EMBEDDING_BATCH_MODE")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some("async" | "ASYNC") => BatchMode::Async,
            _ => BatchMode::Sync,
        };
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .ok()?;
        let query_cache = Cache::builder()
            .max_capacity(1_000)
            .time_to_live(Duration::from_secs(24 * 60 * 60))
            .build();
        Some(Self {
            http,
            api_key,
            model,
            dim,
            max_distance,
            batch_mode,
            query_cache,
        })
    }

    pub fn batch_mode(&self) -> BatchMode {
        self.batch_mode
    }

    pub fn max_distance(&self) -> f64 {
        self.max_distance
    }

    pub(super) fn model_path(&self) -> String {
        if self.model.starts_with("models/") {
            self.model.clone()
        } else {
            format!("models/{}", self.model)
        }
    }

    pub(super) fn document_payload(&self, doc: &DocumentInput, include_model: bool) -> Value {
        let body: String = doc.body.chars().take(MAX_DOC_CHARS).collect();
        let text = format!("title: {} | text: {body}", doc.title.trim());
        if include_model {
            json!({
                "model": self.model_path(),
                "content": { "parts": [{ "text": text }] },
                "outputDimensionality": self.dim,
            })
        } else {
            json!({
                "content": { "parts": [{ "text": text }] },
                "outputDimensionality": self.dim,
            })
        }
    }

    pub async fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        let normalized = query.trim().to_owned();
        if let Some(cached) = self.query_cache.get(&normalized).await {
            return Ok(cached);
        }
        let url = format!("{API_BASE}/{}:embedContent", self.model_path());
        let body = json!({
            "model": self.model_path(),
            "content": { "parts": [{ "text": format!("task: search result | query: {normalized}") }] },
            "outputDimensionality": self.dim,
        });
        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .json(&body)
            .send()
            .await
            .context("Gemini embedContent request failed")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("Gemini embedContent returned {status}: {text}");
        }
        let payload: Value = resp.json().await?;
        let values = extract_values(payload.pointer("/embedding/values"))
            .context("missing embedding values in embedContent response")?;
        self.query_cache.insert(normalized, values.clone()).await;
        Ok(values)
    }

    pub async fn embed_documents_sync(&self, docs: &[DocumentInput]) -> Result<Vec<Vec<f32>>> {
        let url = format!("{API_BASE}/{}:batchEmbedContents", self.model_path());
        let requests: Vec<Value> = docs
            .iter()
            .map(|d| self.document_payload(d, true))
            .collect();
        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .json(&json!({ "requests": requests }))
            .send()
            .await
            .context("Gemini batchEmbedContents request failed")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("Gemini batchEmbedContents returned {status}: {text}");
        }
        let payload: Value = resp.json().await?;
        let embeddings = payload
            .pointer("/embeddings")
            .and_then(Value::as_array)
            .context("missing embeddings array in batchEmbedContents response")?;
        embeddings
            .iter()
            .map(|entry| {
                extract_values(entry.pointer("/values"))
                    .context("missing values in batchEmbedContents item")
            })
            .collect()
    }
}

pub(super) fn extract_values(value: Option<&Value>) -> Option<Vec<f32>> {
    let arr = value?.as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        out.push(v.as_f64()? as f32);
    }
    (!out.is_empty()).then_some(out)
}
