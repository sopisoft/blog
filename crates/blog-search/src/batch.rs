use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    path::Path,
};

use anyhow::Result;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    gemini::{BatchMode, BatchPoll, DocumentInput, GeminiEmbedder},
    vec1::{initialize_schema, prune_removed_posts, upsert_embedding},
};

#[derive(Deserialize, Serialize)]
struct PendingItem {
    slug: String,
    content_hash: String,
}

pub fn content_hash(title: &str, body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(title.as_bytes());
    hasher.update([0]);
    hasher.update(body.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub async fn sync_embeddings(database: &Path, embedder: &GeminiEmbedder) -> Result<usize> {
    let changed = {
        let mut db = Connection::open(database)?;
        initialize_schema(&db)?;
        prune_removed_posts(&mut db)?;
        collect_changed_posts(&db)?
    };
    if changed.is_empty() {
        return Ok(0);
    }

    match embedder.batch_mode() {
        BatchMode::Sync => apply_sync_batch(database, embedder, &changed).await,
        BatchMode::Async => {
            let batch_name = embedder.submit_async_batch(&changed).await?;
            let pending: Vec<PendingItem> = changed
                .iter()
                .map(|doc| PendingItem {
                    slug: doc.slug.clone(),
                    content_hash: doc.content_hash.clone(),
                })
                .collect();
            let items_json = serde_json::to_string(&pending)?;
            let db = Connection::open(database)?;
            db.execute(
                "INSERT OR REPLACE INTO post_embedding_batches (batch_name, items_json, created_at)
                 VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
                params![batch_name, items_json],
            )?;
            Ok(changed.len())
        }
    }
}

async fn apply_sync_batch(
    database: &Path,
    embedder: &GeminiEmbedder,
    changed: &[DocumentInput],
) -> Result<usize> {
    let vectors = embedder.embed_documents_sync(changed).await?;
    let mut db = Connection::open(database)?;
    let mut updated = 0;
    for (doc, vector) in changed.iter().zip(vectors.iter()) {
        upsert_embedding(&mut db, &doc.slug, &doc.content_hash, vector)?;
        updated += 1;
    }
    Ok(updated)
}

pub async fn poll_pending_batches(database: &Path, embedder: &GeminiEmbedder) -> Result<usize> {
    let jobs: Vec<(String, String)> = {
        let db = Connection::open(database)?;
        initialize_schema(&db)?;
        let mut stmt = db.prepare(
            "SELECT batch_name, items_json FROM post_embedding_batches ORDER BY created_at ASC",
        )?;
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut applied = 0;
    for (batch_name, items_json) in jobs {
        match embedder.poll_async_batch(&batch_name).await? {
            BatchPoll::Pending => {}
            BatchPoll::Failed(reason) => {
                eprintln!("Gemini embedding batch {batch_name} failed: {reason}");
                let db = Connection::open(database)?;
                db.execute(
                    "DELETE FROM post_embedding_batches WHERE batch_name = ?1",
                    [&batch_name],
                )?;
            }
            BatchPoll::Succeeded(vectors) => {
                let items: Vec<PendingItem> = serde_json::from_str(&items_json)?;
                let mut db = Connection::open(database)?;
                for (item, vector) in items.iter().zip(vectors) {
                    if let Some(vector) = vector {
                        upsert_embedding(&mut db, &item.slug, &item.content_hash, &vector)?;
                        applied += 1;
                    }
                }
                db.execute(
                    "DELETE FROM post_embedding_batches WHERE batch_name = ?1",
                    [&batch_name],
                )?;
            }
        }
    }
    Ok(applied)
}

fn collect_changed_posts(db: &Connection) -> Result<Vec<DocumentInput>> {
    let existing: HashMap<String, String> = {
        let mut stmt = db.prepare("SELECT slug, content_hash FROM post_embedding_meta")?;
        stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut in_flight = HashSet::<(String, String)>::new();
    {
        let mut stmt = db.prepare("SELECT items_json FROM post_embedding_batches")?;
        for row in stmt.query_map([], |row| row.get::<_, String>(0))? {
            if let Ok(items) = serde_json::from_str::<Vec<PendingItem>>(&row?) {
                for item in items {
                    in_flight.insert((item.slug, item.content_hash));
                }
            }
        }
    }

    let mut stmt = db.prepare("SELECT slug, title, body FROM posts ORDER BY slug")?;
    let mut changed = Vec::new();
    for row in stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })? {
        let (slug, title, body) = row?;
        let hash = content_hash(&title, &body);
        if existing.get(&slug).map(String::as_str) == Some(hash.as_str()) {
            continue;
        }
        if in_flight.contains(&(slug.clone(), hash.clone())) {
            continue;
        }
        changed.push(DocumentInput {
            slug,
            content_hash: hash,
            title,
            body,
        });
    }
    Ok(changed)
}
