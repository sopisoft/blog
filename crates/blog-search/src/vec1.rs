use std::{ffi::c_char, ptr, sync::Once};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

unsafe extern "C" {
    fn sqlite3_vec1_extra_init(z: *const c_char) -> i32;
}

static REGISTER: Once = Once::new();

pub fn register_vec1() {
    REGISTER.call_once(|| {
        let rc = unsafe { sqlite3_vec1_extra_init(ptr::null()) };
        assert_eq!(rc, 0, "failed to register SQLite vec1 extension");
    });
}

pub fn initialize_schema(db: &Connection) -> rusqlite::Result<()> {
    register_vec1();
    db.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS post_vec USING vec1(vector);
         CREATE TABLE IF NOT EXISTS post_embedding_meta (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             slug TEXT UNIQUE NOT NULL,
             content_hash TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS post_embedding_batches (
             batch_name TEXT PRIMARY KEY NOT NULL,
             items_json TEXT NOT NULL,
             created_at TEXT NOT NULL
         );",
    )
}

pub fn encode_f32(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(std::mem::size_of_val(values));
    for &value in values {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
    bytes
}

pub fn upsert_embedding(
    db: &mut Connection,
    slug: &str,
    content_hash: &str,
    vector: &[f32],
) -> rusqlite::Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM post_embedding_meta WHERE slug = ?1",
            [slug],
            |row| row.get(0),
        )
        .optional()?;
    let blob = encode_f32(vector);
    if let Some(id) = existing {
        tx.execute(
            "UPDATE post_embedding_meta SET content_hash = ?1 WHERE id = ?2",
            params![content_hash, id],
        )?;
        tx.execute("DELETE FROM post_vec WHERE rowid = ?1", [id])?;
        tx.execute(
            "INSERT INTO post_vec(rowid, vector) VALUES (?1, ?2)",
            params![id, blob],
        )?;
    } else {
        tx.execute(
            "INSERT INTO post_embedding_meta (slug, content_hash) VALUES (?1, ?2)",
            params![slug, content_hash],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO post_vec(rowid, vector) VALUES (?1, ?2)",
            params![id, blob],
        )?;
    }
    tx.commit()
}

pub fn prune_removed_posts(db: &mut Connection) -> rusqlite::Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stale: Vec<i64> = {
        let mut stmt = tx.prepare(
            "SELECT id FROM post_embedding_meta
             WHERE slug NOT IN (SELECT slug FROM posts)",
        )?;
        stmt.query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for id in stale {
        tx.execute("DELETE FROM post_vec WHERE rowid = ?1", [id])?;
        tx.execute("DELETE FROM post_embedding_meta WHERE id = ?1", [id])?;
    }
    tx.commit()
}

pub const DEFAULT_MAX_DISTANCE: f64 = 0.35;

pub fn knn_search(
    db: &Connection,
    query_vector: &[f32],
    limit: usize,
    max_distance: f64,
) -> rusqlite::Result<Vec<(String, f64)>> {
    let count: i64 = db.query_row("SELECT COUNT(*) FROM post_embedding_meta", [], |row| {
        row.get(0)
    })?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let blob = encode_f32(query_vector);
    let k = limit.clamp(1, 100);
    let params_json = format!("{{K: {k}}}");
    let mut stmt = db.prepare(
        "SELECT m.slug, vec1_cos_distance(?1, v.vector) AS dist
         FROM post_vec(?1, ?2) AS v
         JOIN post_embedding_meta AS m ON m.id = v.rowid
         JOIN posts AS p ON p.slug = m.slug
         WHERE julianday(p.published_at) <= julianday('now')
           AND vec1_cos_distance(?1, v.vector) <= ?3
         ORDER BY dist ASC
         LIMIT ?4",
    )?;
    stmt.query_map(params![blob, params_json, max_distance, k as i64], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec1_virtual_table_and_cosine_knn_work() -> rusqlite::Result<()> {
        register_vec1();
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE posts (
                slug TEXT PRIMARY KEY NOT NULL,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                published_at TEXT NOT NULL
            );",
        )?;
        initialize_schema(&db)?;
        db.execute(
            "INSERT INTO posts VALUES ('rust', 'Rust', 'systems', '2026-01-01T00:00:00Z')",
            [],
        )?;
        db.execute(
            "INSERT INTO posts VALUES ('cooking', 'Cooking', 'pasta', '2026-01-01T00:00:00Z')",
            [],
        )?;
        upsert_embedding(&mut db, "rust", "h1", &[1.0, 0.0, 0.0, 0.0])?;
        upsert_embedding(&mut db, "cooking", "h2", &[0.0, 1.0, 0.0, 0.0])?;

        let hits = knn_search(&db, &[0.95, 0.05, 0.0, 0.0], 5, DEFAULT_MAX_DISTANCE)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, "rust");
        assert!(hits[0].1 < DEFAULT_MAX_DISTANCE);
        Ok(())
    }
}
