use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params_from_iter, types::Value};

use crate::query::Expr;

use super::{Feed, Post, post_tags};

fn posts(db: &Connection, feed: Feed, expr: Option<&Expr>) -> rusqlite::Result<Vec<Post>> {
    let mut sql = format!(
        "SELECT slug, title, published_at FROM posts
         WHERE julianday(published_at) <= julianday('now'){}",
        feed.sql_clause(),
    );
    let mut values = Vec::new();
    if let Some(expr) = expr {
        sql.push_str(" AND ");
        sql.push_str(&expr.to_sql(&mut values));
    }
    sql.push_str(" ORDER BY julianday(published_at) DESC, slug");
    let mut statement = db.prepare(&sql)?;
    let rows: Vec<(String, String, String)> = statement
        .query_map(params_from_iter(values), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(slug, title, published_at)| {
            let tags = post_tags(db, &slug)?;
            Ok(Post {
                slug,
                title,
                published_at,
                tags,
            })
        })
        .collect()
}

pub fn search_posts(
    db: &Connection,
    feed: Feed,
    expr: Option<&Expr>,
    query_vector: Option<&[f32]>,
    max_distance: f64,
) -> rusqlite::Result<Vec<Post>> {
    let keyword_posts = posts(db, feed, expr)?;
    let (Some(expr), Some(vector)) = (expr, query_vector) else {
        return Ok(keyword_posts);
    };
    let vector_hits = blog_search::knn_search(db, vector, 20, max_distance).unwrap_or_default();
    if vector_hits.is_empty() {
        return Ok(keyword_posts);
    }
    let kw_slugs: Vec<String> = keyword_posts.iter().map(|p| p.slug.clone()).collect();
    let ranked = blog_search::fuse_rrf(&kw_slugs, &vector_hits);
    let mut by_slug: HashMap<String, Post> = keyword_posts
        .into_iter()
        .map(|post| (post.slug.clone(), post))
        .collect();
    let mut result = Vec::with_capacity(ranked.len());
    for slug in ranked {
        if let Some(post) = by_slug.remove(&slug) {
            result.push(post);
        } else if let Some(post) = post_summary(db, feed, &slug, expr)? {
            result.push(post);
        }
    }
    Ok(result)
}

fn post_summary(
    db: &Connection,
    feed: Feed,
    slug: &str,
    expr: &Expr,
) -> rusqlite::Result<Option<Post>> {
    let mut values = vec![Value::Text(slug.to_owned())];
    let constraint = expr.to_constraint_sql(&mut values);
    let sql = format!(
        "SELECT slug, title, published_at FROM posts
         WHERE slug = ?1 AND julianday(published_at) <= julianday('now'){} AND {constraint}",
        feed.sql_clause(),
    );
    let row = db
        .query_row(&sql, params_from_iter(values), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .optional()?;
    match row {
        Some((slug, title, published_at)) => {
            let tags = post_tags(db, &slug)?;
            Ok(Some(Post {
                slug,
                title,
                published_at,
                tags,
            }))
        }
        None => Ok(None),
    }
}
