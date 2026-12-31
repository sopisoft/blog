mod search;

#[cfg(test)]
mod tests;

use std::{collections::HashMap, path::Path};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use blog::links;

pub use search::search_posts;

const SCHEMA: &str = include_str!("../../migrations/0001_posts.sql");
const CMS_SCHEMA: &str = include_str!("../../migrations/0002_cms.sql");

pub const SHORT_TAG: &str = "short";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    Articles,
    Shorts,
}

impl Feed {
    pub fn path(self) -> &'static str {
        match self {
            Self::Articles => "/",
            Self::Shorts => "/shorts",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Articles => "記事",
            Self::Shorts => "ショート",
        }
    }

    pub(super) fn sql_clause(self) -> &'static str {
        match self {
            Self::Articles => {
                " AND NOT EXISTS (SELECT 1 FROM cms_post_tags WHERE slug = posts.slug AND lower(tag) = 'short')"
            }
            Self::Shorts => {
                " AND EXISTS (SELECT 1 FROM cms_post_tags WHERE slug = posts.slug AND lower(tag) = 'short')"
            }
        }
    }
}

pub struct Post {
    pub slug: String,
    pub title: String,
    pub published_at: String,
    pub tags: Vec<String>,
}

impl Post {
    pub fn is_short(&self) -> bool {
        self.tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case(SHORT_TAG))
    }

    pub fn display_tags(&self) -> Vec<String> {
        self.tags
            .iter()
            .filter(|tag| !tag.eq_ignore_ascii_case(SHORT_TAG))
            .cloned()
            .collect()
    }
}

pub struct FeedEntry {
    pub post: Post,
    pub body: String,
}

pub struct Detail {
    pub post: Post,
    pub description: Option<String>,
    pub text: String,
    pub html: Option<String>,
}

pub fn initialize(path: &Path) -> rusqlite::Result<()> {
    blog_search::register_vec1();
    let mut db = Connection::open(path)?;
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute_batch(SCHEMA)?;
    transaction.execute_batch(CMS_SCHEMA)?;
    transaction.commit()?;
    blog_search::initialize_schema(&db)
}

pub(super) fn post_tags(db: &Connection, slug: &str) -> rusqlite::Result<Vec<String>> {
    let mut stmt = db.prepare("SELECT tag FROM cms_post_tags WHERE slug = ?1 ORDER BY tag")?;
    stmt.query_map([slug], |row| row.get(0))?.collect()
}

pub fn all_tags(db: &Connection, feed: Feed) -> rusqlite::Result<Vec<String>> {
    let sql = format!(
        "SELECT DISTINCT cms_post_tags.tag
         FROM cms_post_tags
         JOIN posts ON posts.slug = cms_post_tags.slug
         WHERE julianday(posts.published_at) <= julianday('now')
           AND lower(cms_post_tags.tag) != 'short'{}
         ORDER BY cms_post_tags.tag",
        feed.sql_clause(),
    );
    let mut stmt = db.prepare(&sql)?;
    stmt.query_map([], |row| row.get(0))?.collect()
}

pub fn article_targets(db: &Connection) -> rusqlite::Result<HashMap<String, links::Target>> {
    let mut stmt = db.prepare(
        "SELECT cms_article_ids.id, cms_article_ids.slug, cms_article_ids.title
         FROM cms_article_ids
         JOIN posts ON posts.slug = cms_article_ids.slug
         WHERE julianday(posts.published_at) <= julianday('now')",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            links::Target {
                slug: row.get(1)?,
                title: row.get(2)?,
            },
        ))
    })?;
    rows.collect()
}

pub fn feed_entries(db: &Connection, limit: usize) -> rusqlite::Result<Vec<FeedEntry>> {
    let mut stmt = db.prepare(
        "SELECT posts.slug, posts.title, posts.published_at,
                COALESCE(NULLIF(cms_post_descriptions.description, ''), posts.body)
         FROM posts
         LEFT JOIN cms_post_descriptions ON cms_post_descriptions.slug = posts.slug
         WHERE julianday(posts.published_at) <= julianday('now')
         ORDER BY julianday(posts.published_at) DESC, posts.slug
         LIMIT ?1",
    )?;
    let rows: Vec<(String, String, String, String)> = stmt
        .query_map([limit as i64], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(slug, title, published_at, body)| {
            let tags = post_tags(db, &slug)?;
            Ok(FeedEntry {
                post: Post {
                    slug,
                    title,
                    published_at,
                    tags,
                },
                body,
            })
        })
        .collect()
}

pub fn post(db: &Connection, slug: &str) -> rusqlite::Result<Option<Detail>> {
    let row = db
        .query_row(
            "SELECT posts.slug, title, published_at, body, html, cms_post_descriptions.description
             FROM posts
             LEFT JOIN cms_articles ON cms_articles.slug = posts.slug
             LEFT JOIN cms_post_descriptions ON cms_post_descriptions.slug = posts.slug
             WHERE posts.slug = ?1 AND julianday(published_at) <= julianday('now')",
            [slug],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .optional()?;
    match row {
        Some((slug, title, published_at, text, html, description)) => {
            let tags = post_tags(db, &slug)?;
            Ok(Some(Detail {
                post: Post {
                    slug,
                    title,
                    published_at,
                    tags,
                },
                description: description.filter(|d| !d.trim().is_empty()),
                text,
                html,
            }))
        }
        None => Ok(None),
    }
}

pub fn image_mime(db: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT mime FROM cms_media JOIN posts USING (slug)
         WHERE id = ?1 AND julianday(published_at) <= julianday('now')
           AND mime IN ('image/png', 'image/jpeg', 'image/gif', 'image/webp') LIMIT 1",
        [id],
        |row| row.get(0),
    )
    .optional()
}

pub fn og_image(db: &Connection, slug: &str) -> rusqlite::Result<Option<Vec<u8>>> {
    if slug == "__site__" {
        return db
            .query_row(
                "SELECT png FROM cms_og_images WHERE slug = '__site__'",
                [],
                |row| row.get(0),
            )
            .optional();
    }
    db.query_row(
        "SELECT cms_og_images.png FROM cms_og_images
         JOIN posts ON posts.slug = cms_og_images.slug
         WHERE cms_og_images.slug = ?1 AND julianday(posts.published_at) <= julianday('now')",
        [slug],
        |row| row.get(0),
    )
    .optional()
}
