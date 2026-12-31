use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::{API_BASE, BatchPoll, DocumentInput, GeminiEmbedder, extract_values};

impl GeminiEmbedder {
    pub async fn submit_async_batch(&self, docs: &[DocumentInput]) -> Result<String> {
        let url = format!("{API_BASE}/{}:asyncBatchEmbedContent", self.model_path());
        let requests: Vec<Value> = docs
            .iter()
            .map(|doc| {
                json!({
                    "request": self.document_payload(doc, false),
                    "metadata": { "key": doc.slug },
                })
            })
            .collect();
        let body = json!({
            "batch": {
                "displayName": format!("blog-posts-{}", docs.len()),
                "inputConfig": {
                    "requests": { "requests": requests }
                }
            }
        });
        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .json(&body)
            .send()
            .await
            .context("Gemini asyncBatchEmbedContent request failed")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("Gemini asyncBatchEmbedContent returned {status}: {text}");
        }
        let payload: Value = resp.json().await?;
        let name = payload
            .get("name")
            .and_then(Value::as_str)
            .context("missing batch operation name in asyncBatchEmbedContent response")?;
        Ok(name.to_owned())
    }

    pub async fn poll_async_batch(&self, batch_name: &str) -> Result<BatchPoll> {
        let url = format!("{API_BASE}/{batch_name}");
        let resp = self
            .http
            .get(&url)
            .header("x-goog-api-key", &self.api_key)
            .send()
            .await
            .context("Gemini batch poll request failed")?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            bail!("Gemini batch poll returned {status}: {text}");
        }
        let payload: Value = resp.json().await?;
        if let Some(err) = payload.get("error") {
            return Ok(BatchPoll::Failed(err.to_string()));
        }
        let state = payload
            .pointer("/metadata/state")
            .or_else(|| payload.get("state"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(
            state,
            "BATCH_STATE_FAILED" | "FAILED" | "BATCH_STATE_CANCELLED" | "CANCELLED"
        ) {
            return Ok(BatchPoll::Failed(format!("batch ended with state {state}")));
        }
        let done = payload
            .get("done")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || matches!(state, "BATCH_STATE_SUCCEEDED" | "SUCCEEDED");
        if !done {
            return Ok(BatchPoll::Pending);
        }
        let items = payload
            .pointer("/response/inlinedResponses/inlinedResponses")
            .or_else(|| payload.pointer("/dest/inlinedEmbedContentResponses"))
            .and_then(Value::as_array)
            .context("missing inline responses in completed batch operation")?;
        let vectors = items
            .iter()
            .map(|item| {
                extract_values(
                    item.pointer("/response/embedding/values")
                        .or_else(|| item.pointer("/embedding/values")),
                )
            })
            .collect();
        Ok(BatchPoll::Succeeded(vectors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "calls live Gemini API using GEMINI_API_KEY"]
    async fn live_gemini_embedding_query_and_async_batch_work() -> Result<()> {
        let embedder = GeminiEmbedder::from_env().context("GEMINI_API_KEY is not set")?;
        let query_vec = embedder.embed_query("Rust SQLite vector search").await?;
        assert_eq!(query_vec.len(), embedder.dim);

        let docs = [
            DocumentInput {
                slug: "rust-vec".into(),
                content_hash: "h1".into(),
                title: "Rust と SQLite vec1".into(),
                body: "Rust から SQLite の vec1 仮想テーブルを使ってベクトル検索する。".into(),
            },
            DocumentInput {
                slug: "pasta".into(),
                content_hash: "h2".into(),
                title: "ペペロンチーノの作り方".into(),
                body: "にんにくと唐辛子をオリーブオイルで炒めてパスタを和える。".into(),
            },
        ];
        let vectors = embedder.embed_documents_sync(&docs).await?;
        assert_eq!(vectors.len(), 2);
        assert_eq!(vectors[0].len(), embedder.dim);

        crate::vec1::register_vec1();
        let mut db = rusqlite::Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE posts (
                slug TEXT PRIMARY KEY NOT NULL,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                published_at TEXT NOT NULL
            );",
        )?;
        crate::vec1::initialize_schema(&db)?;
        for (doc, vector) in docs.iter().zip(vectors.iter()) {
            db.execute(
                "INSERT INTO posts VALUES (?1, ?2, ?3, '2026-01-01T00:00:00Z')",
                rusqlite::params![doc.slug, doc.title, doc.body],
            )?;
            crate::vec1::upsert_embedding(&mut db, &doc.slug, &doc.content_hash, vector)?;
        }
        let hits = crate::vec1::knn_search(&db, &query_vec, 2, embedder.max_distance())?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, "rust-vec");
        Ok(())
    }
}
