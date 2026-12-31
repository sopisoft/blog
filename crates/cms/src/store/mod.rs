mod queries;
mod types;

use std::{fs, path::PathBuf};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

pub use types::{Article, HistoryEntry, Media, Metadata};

pub const DRAFTS: &str = "drafts";
pub const PUBLIC: &str = "published";
pub const HISTORY_LIMIT: i64 = 30;

pub struct Store {
    pub directory: PathBuf,
    pub database: PathBuf,
}

impl Store {
    pub fn initialize(&self) -> Result<()> {
        fs::create_dir_all(self.media_dir())?;
        let db = self.cms_db()?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS cms_drafts (
                 slug TEXT PRIMARY KEY NOT NULL,
                 revision TEXT NOT NULL,
                 metadata_json TEXT NOT NULL,
                 source TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS cms_published (
                 slug TEXT PRIMARY KEY NOT NULL,
                 revision TEXT NOT NULL,
                 metadata_json TEXT NOT NULL,
                 source TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS cms_published_head (
                 singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                 revision TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS cms_history (
                 seq INTEGER PRIMARY KEY AUTOINCREMENT,
                 id TEXT UNIQUE NOT NULL,
                 slug TEXT NOT NULL,
                 created_at TEXT NOT NULL,
                 action TEXT NOT NULL,
                 metadata_json TEXT NOT NULL,
                 source TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_cms_history_slug
                 ON cms_history (slug, seq DESC);",
        )?;
        Ok(())
    }

    pub fn media_dir(&self) -> PathBuf {
        self.directory.join("media")
    }

    pub fn cms_db(&self) -> rusqlite::Result<Connection> {
        Connection::open(self.directory.join("cms.sqlite3"))
    }

    pub fn change(
        &self,
        reference: &str,
        slug: &str,
        article: Option<&Article>,
        action: &str,
    ) -> Result<String> {
        let mut db = self.cms_db()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision = uuid::Uuid::new_v4().simple().to_string();
        let now: String =
            tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |row| {
                row.get(0)
            })?;

        match reference {
            DRAFTS => {
                if let Some(article) = article {
                    let metadata_json = serde_json::to_string(&article.metadata)?;
                    let existing: Option<(String, String, String)> = tx
                        .query_row(
                            "SELECT revision, metadata_json, source FROM cms_drafts WHERE slug = ?1",
                            [slug],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                        )
                        .optional()?;
                    if let Some((prev_rev, prev_meta, prev_source)) = existing
                        && prev_meta == metadata_json
                        && prev_source == article.source
                    {
                        tx.commit()?;
                        return Ok(prev_rev);
                    }
                    tx.execute(
                        "INSERT INTO cms_drafts (slug, revision, metadata_json, source)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(slug) DO UPDATE SET
                           revision = excluded.revision,
                           metadata_json = excluded.metadata_json,
                           source = excluded.source",
                        params![slug, &revision, &metadata_json, &article.source],
                    )?;
                    tx.execute(
                        "INSERT INTO cms_history (id, slug, created_at, action, metadata_json, source)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![&revision, slug, &now, action, &metadata_json, &article.source],
                    )?;
                    tx.execute(
                        "DELETE FROM cms_history
                         WHERE slug = ?1
                           AND seq NOT IN (
                               SELECT seq FROM cms_history
                               WHERE slug = ?1
                               ORDER BY seq DESC
                               LIMIT ?2
                           )",
                        params![slug, HISTORY_LIMIT],
                    )?;
                } else {
                    tx.execute("DELETE FROM cms_drafts WHERE slug = ?1", [slug])?;
                }
            }
            PUBLIC => {
                if let Some(article) = article {
                    let metadata_json = serde_json::to_string(&article.metadata)?;
                    tx.execute(
                        "INSERT INTO cms_published (slug, revision, metadata_json, source)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(slug) DO UPDATE SET
                           revision = excluded.revision,
                           metadata_json = excluded.metadata_json,
                           source = excluded.source",
                        params![slug, &revision, &metadata_json, &article.source],
                    )?;
                } else {
                    tx.execute("DELETE FROM cms_published WHERE slug = ?1", [slug])?;
                }
                tx.execute(
                    "INSERT INTO cms_published_head (singleton, revision)
                     VALUES (1, ?1)
                     ON CONFLICT(singleton) DO UPDATE SET revision = excluded.revision",
                    [&revision],
                )?;
            }
            other => anyhow::bail!("unsupported store reference: {other}"),
        }

        tx.commit()?;
        Ok(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpublishing_keeps_draft_and_history() -> Result<()> {
        let data = tempfile::tempdir()?;
        let store = Store {
            directory: data.path().to_owned(),
            database: data.path().join("blog.sqlite3"),
        };
        store.initialize()?;
        let article = Article {
            source: "本文".into(),
            metadata: Metadata {
                url_slug: None,
                description: None,
                title: "記事".into(),
                published_at: None,
                tags: Vec::new(),
                media: Vec::new(),
            },
        };
        let draft = store.change(DRAFTS, "article", Some(&article), "Save")?;
        store.change(PUBLIC, "article", Some(&article), "Publish")?;
        store.change(PUBLIC, "article", None, "Unpublish")?;
        assert!(store.slugs(PUBLIC)?.is_empty());
        assert!(store.article(PUBLIC, "article")?.is_none());
        assert_eq!(store.article(&draft, "article")?.unwrap().source, "本文");
        assert_eq!(
            store.draft_version("article")?.as_deref(),
            Some(draft.as_str())
        );
        assert_eq!(store.history("article")?.len(), 1);
        Ok(())
    }
}
