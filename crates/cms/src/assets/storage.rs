use std::{
    fmt::Write as _,
    fs,
    io::{self, Write},
};

use anyhow::Result;
use axum::http::StatusCode;
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::store::Store;

use super::paths::{content_type, valid_id};

pub(super) fn db(store: &Store) -> rusqlite::Result<Connection> {
    store.cms_db()
}

pub fn initialize(store: &Store) -> Result<()> {
    let db = db(store)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS binaries (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            mime TEXT NOT NULL,
            superseded INTEGER NOT NULL DEFAULT 0,
            folder TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS binary_deletions (
            id TEXT PRIMARY KEY NOT NULL
        )",
    )?;
    let _ = db.execute(
        "ALTER TABLE binaries ADD COLUMN superseded INTEGER NOT NULL DEFAULT 0",
        [],
    );
    let _ = db.execute(
        "ALTER TABLE binaries ADD COLUMN folder TEXT NOT NULL DEFAULT ''",
        [],
    );
    let pending = db
        .prepare("SELECT id FROM binary_deletions")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in pending {
        if let Err(error) = finish_deletion(store, &db, &id) {
            eprintln!("binary {id} remains queued for deletion: {error:#}");
        }
    }
    Ok(())
}

pub(super) fn finish_deletion(store: &Store, db: &Connection, id: &str) -> Result<()> {
    anyhow::ensure!(valid_id(id), "invalid pending binary ID");
    match fs::remove_file(store.media_dir().join(id)) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    db.execute("DELETE FROM binary_deletions WHERE id = ?1", [id])?;
    Ok(())
}

pub fn deletion_pending(store: &Store, id: &str) -> Result<bool> {
    Ok(db(store)?.query_row(
        "SELECT EXISTS(SELECT 1 FROM binary_deletions WHERE id = ?1)",
        [id],
        |row| row.get(0),
    )?)
}

fn content_id(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut id = String::with_capacity(32);
    for byte in &digest[..16] {
        let _ = write!(&mut id, "{byte:02x}");
    }
    id
}

pub fn persist_binary(store: &Store, name: &str, bytes: &[u8]) -> Result<String> {
    persist_binary_in_folder(store, name, bytes, None)
}

pub fn persist_binary_in_folder(
    store: &Store,
    name: &str,
    bytes: &[u8],
    folder: Option<&str>,
) -> Result<String> {
    let id = content_id(bytes);
    let file = store.media_dir().join(&id);
    let mut created_file = false;
    if !file.is_file() {
        let mut temp = tempfile::NamedTempFile::new_in(store.media_dir())?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        match temp.persist_noclobber(&file) {
            Ok(_) => created_file = true,
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    let result = db(store).and_then(|db| match folder {
        Some(folder) => db.execute(
            "INSERT INTO binaries (id, name, mime, superseded, folder) VALUES (?1, ?2, ?3, 0, ?4)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, superseded = 0, folder = excluded.folder",
            (&id, name, content_type(bytes), folder),
        ),
        None => db.execute(
            "INSERT INTO binaries (id, name, mime, superseded) VALUES (?1, ?2, ?3, 0)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, superseded = 0",
            (&id, name, content_type(bytes)),
        ),
    });
    if let Err(error) = result {
        if created_file {
            let _ = fs::remove_file(file);
        }
        return Err(error.into());
    }
    Ok(id)
}

pub fn mark_superseded(store: &Store, id: &str) -> Result<()> {
    db(store)?.execute("UPDATE binaries SET superseded = 1 WHERE id = ?1", [id])?;
    Ok(())
}

pub fn rename_binary(store: &Store, id: &str, name: &str, fallback_mime: &str) -> Result<()> {
    let db = db(store)?;
    let updated = db.execute("UPDATE binaries SET name = ?1 WHERE id = ?2", (name, id))?;
    if updated == 0 {
        db.execute(
            "INSERT INTO binaries (id, name, mime, superseded) VALUES (?1, ?2, ?3, 0)",
            (id, name, fallback_mime),
        )?;
    }
    Ok(())
}

pub fn move_binary_folder(
    store: &Store,
    id: &str,
    folder: &str,
    fallback_name: &str,
    fallback_mime: &str,
) -> Result<()> {
    let db = db(store)?;
    let updated = db.execute(
        "UPDATE binaries SET folder = ?1 WHERE id = ?2",
        (folder, id),
    )?;
    if updated == 0 {
        db.execute(
            "INSERT INTO binaries (id, name, mime, superseded, folder) VALUES (?1, ?2, ?3, 0, ?4)",
            (id, fallback_name, fallback_mime, folder),
        )?;
    }
    Ok(())
}

pub fn rename_folder_prefix(store: &Store, from: &str, to: &str) -> Result<usize> {
    let mut db = db(store)?;
    let tx = db.transaction()?;
    let rows: Vec<(String, String)> = {
        let mut stmt =
            tx.prepare("SELECT id, folder FROM binaries WHERE folder = ?1 OR folder LIKE ?2")?;
        let prefix = format!("{from}/%");
        stmt.query_map((from, prefix), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut updated = 0usize;
    for (id, current) in rows {
        let next = if current == from {
            to.to_owned()
        } else if let Some(rest) = current.strip_prefix(&format!("{from}/")) {
            if to.is_empty() {
                rest.to_owned()
            } else {
                format!("{to}/{rest}")
            }
        } else {
            continue;
        };
        tx.execute("UPDATE binaries SET folder = ?1 WHERE id = ?2", (next, id))?;
        updated += 1;
    }
    tx.commit()?;
    Ok(updated)
}

pub(super) fn queue_and_delete(store: &Store, id: &str) -> Result<StatusCode> {
    // Commit the deletion intent before touching the file so startup can
    // finish the operation if the process stops between the two writes.
    let mut db = db(store)?;
    let tx = db.transaction()?;
    tx.execute("INSERT OR IGNORE INTO binary_deletions VALUES (?1)", [id])?;
    tx.execute("DELETE FROM binaries WHERE id = ?1", [id])?;
    tx.commit()?;
    if let Err(error) = finish_deletion(store, &db, id) {
        eprintln!("binary {id} remains queued for deletion: {error:#}");
        return Ok(StatusCode::ACCEPTED);
    }
    Ok(StatusCode::NO_CONTENT)
}
