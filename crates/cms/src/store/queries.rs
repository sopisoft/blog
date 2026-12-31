use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use super::{Article, DRAFTS, HISTORY_LIMIT, HistoryEntry, Metadata, PUBLIC, Store};

impl Store {
    pub fn head(&self, reference: &str) -> Result<Option<String>> {
        let db = self.cms_db()?;
        match reference {
            PUBLIC => Ok(db
                .query_row(
                    "SELECT revision FROM cms_published_head WHERE singleton = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?),
            DRAFTS => Ok(db
                .query_row(
                    "SELECT id FROM cms_history ORDER BY seq DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?),
            _ => Ok(None),
        }
    }

    pub fn revision(&self, reference: &str, slug: &str) -> Result<Option<String>> {
        let db = self.cms_db()?;
        match reference {
            DRAFTS => Ok(db
                .query_row(
                    "SELECT revision FROM cms_drafts WHERE slug = ?1",
                    [slug],
                    |row| row.get(0),
                )
                .optional()?),
            PUBLIC => Ok(db
                .query_row(
                    "SELECT revision FROM cms_published WHERE slug = ?1",
                    [slug],
                    |row| row.get(0),
                )
                .optional()?),
            other => {
                let head = self.head(PUBLIC)?;
                if head.as_deref() == Some(other) {
                    Ok(db
                        .query_row(
                            "SELECT revision FROM cms_published WHERE slug = ?1",
                            [slug],
                            |row| row.get(0),
                        )
                        .optional()?)
                } else {
                    Ok(db
                        .query_row(
                            "SELECT id FROM cms_history WHERE id = ?1 AND slug = ?2",
                            [other, slug],
                            |row| row.get(0),
                        )
                        .optional()?)
                }
            }
        }
    }

    pub fn draft_version(&self, slug: &str) -> Result<Option<String>> {
        self.revision(DRAFTS, slug)
    }

    pub fn article(&self, reference: &str, slug: &str) -> Result<Option<Article>> {
        let db = self.cms_db()?;
        let row: Option<(String, String)> = match reference {
            DRAFTS => db
                .query_row(
                    "SELECT metadata_json, source FROM cms_drafts WHERE slug = ?1",
                    [slug],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?,
            PUBLIC => db
                .query_row(
                    "SELECT metadata_json, source FROM cms_published WHERE slug = ?1",
                    [slug],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?,
            other => {
                let head = self.head(PUBLIC)?;
                if head.as_deref() == Some(other) {
                    db.query_row(
                        "SELECT metadata_json, source FROM cms_published WHERE slug = ?1",
                        [slug],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?
                } else {
                    db.query_row(
                        "SELECT metadata_json, source FROM cms_history WHERE id = ?1 AND slug = ?2",
                        [other, slug],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()?
                }
            }
        };
        let Some((metadata_json, source)) = row else {
            return Ok(None);
        };
        Ok(Some(Article {
            metadata: serde_json::from_str(&metadata_json)?,
            source,
        }))
    }

    pub fn slugs(&self, reference: &str) -> Result<Vec<String>> {
        let db = self.cms_db()?;
        let query = match reference {
            DRAFTS => "SELECT slug FROM cms_drafts ORDER BY slug",
            PUBLIC => "SELECT slug FROM cms_published ORDER BY slug",
            other => {
                if self.head(PUBLIC)?.as_deref() == Some(other) {
                    "SELECT slug FROM cms_published ORDER BY slug"
                } else {
                    return Ok(Vec::new());
                }
            }
        };
        let mut statement = db.prepare(query)?;
        let slugs = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(slugs)
    }

    pub fn asset_history(&self) -> Result<Vec<(String, Metadata)>> {
        let db = self.cms_db()?;
        let mut statement = db.prepare("SELECT slug, metadata_json FROM cms_history")?;
        let mut entries = Vec::new();
        for row in statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })? {
            let (slug, metadata_json) = row?;
            entries.push((slug, serde_json::from_str(&metadata_json)?));
        }
        Ok(entries)
    }

    pub fn history(&self, slug: &str) -> Result<Vec<HistoryEntry>> {
        let db = self.cms_db()?;
        let mut statement = db.prepare(
            "SELECT id, created_at, action FROM cms_history
             WHERE slug = ?1
             ORDER BY seq DESC
             LIMIT ?2",
        )?;
        let entries = statement
            .query_map(params![slug, HISTORY_LIMIT], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .map(|row| {
                let (id, date, raw_action) = row?;
                let action = match raw_action.as_str() {
                    "Create" => "作成",
                    "Save" => "保存",
                    "Attach" => "添付を追加",
                    "Detach" => "ファイルの参照を解除",
                    "Move" => "仮想パスを変更",
                    "Restore" => "復元",
                    _ => "編集",
                };
                Ok(HistoryEntry { id, date, action })
            })
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(entries)
    }
}
