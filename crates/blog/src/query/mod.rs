mod parser;

use rusqlite::types::Value;

pub use parser::parse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Not(Box<Expr>),
    Atom(Atom),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    Text(String),
    Tag(String),
    Since(String),
    Until(String),
}

pub fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit())
}

impl Expr {
    pub fn to_sql(&self, values: &mut Vec<Value>) -> String {
        self.build_sql(values, false, false)
    }

    /// Compiles constraints for filtering vector search hits: positive text atoms
    /// become `1 = 1` while `#tag`, `since:`, `until:`, and `-` negations remain enforced.
    pub fn to_constraint_sql(&self, values: &mut Vec<Value>) -> String {
        self.build_sql(values, true, false)
    }

    fn build_sql(
        &self,
        values: &mut Vec<Value>,
        relax_positive_text: bool,
        negated: bool,
    ) -> String {
        match self {
            Expr::And(items) => join_sql(items, " AND ", values, relax_positive_text, negated),
            Expr::Or(items) => join_sql(items, " OR ", values, relax_positive_text, negated),
            Expr::Not(inner) => format!(
                "(NOT {})",
                inner.build_sql(values, relax_positive_text, !negated)
            ),
            Expr::Atom(atom) => match atom {
                Atom::Text(_) if relax_positive_text && !negated => "1 = 1".into(),
                Atom::Text(text) => {
                    let idx = push_text(values, text);
                    format!(
                        "(instr(lower(title), lower(?{idx})) > 0 OR instr(lower(body), lower(?{idx})) > 0)"
                    )
                }
                Atom::Tag(tag) => {
                    let idx = push_text(values, tag);
                    format!(
                        "EXISTS (SELECT 1 FROM cms_post_tags WHERE slug = posts.slug AND lower(tag) = lower(?{idx}))"
                    )
                }
                Atom::Since(date) => {
                    let idx = push_text(values, date);
                    format!("substr(published_at, 1, 10) >= ?{idx}")
                }
                Atom::Until(date) => {
                    let idx = push_text(values, date);
                    format!("substr(published_at, 1, 10) <= ?{idx}")
                }
            },
        }
    }

    pub fn semantic_query(&self) -> String {
        let mut terms = Vec::new();
        self.collect_positive_text(&mut terms, false);
        terms.join(" ")
    }

    fn collect_positive_text(&self, out: &mut Vec<String>, negated: bool) {
        match self {
            Expr::And(items) | Expr::Or(items) => {
                for item in items {
                    item.collect_positive_text(out, negated);
                }
            }
            Expr::Not(inner) => inner.collect_positive_text(out, !negated),
            Expr::Atom(Atom::Text(text)) if !negated => out.push(text.clone()),
            Expr::Atom(_) => {}
        }
    }

    pub fn positive_tags(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_positive_tags(&mut out, false);
        out
    }

    fn collect_positive_tags(&self, out: &mut Vec<String>, negated: bool) {
        match self {
            Expr::And(items) | Expr::Or(items) => {
                for item in items {
                    item.collect_positive_tags(out, negated);
                }
            }
            Expr::Not(inner) => inner.collect_positive_tags(out, !negated),
            Expr::Atom(Atom::Tag(tag)) if !negated => out.push(tag.clone()),
            Expr::Atom(_) => {}
        }
    }
}

fn join_sql(
    items: &[Expr],
    op: &str,
    values: &mut Vec<Value>,
    relax_positive_text: bool,
    negated: bool,
) -> String {
    let parts: Vec<String> = items
        .iter()
        .map(|item| item.build_sql(values, relax_positive_text, negated))
        .collect();
    format!("({})", parts.join(op))
}

fn push_text(values: &mut Vec<Value>, text: &str) -> usize {
    values.push(Value::Text(text.to_owned()));
    values.len()
}

pub fn toggle_tag(query: &str, tag: &str) -> String {
    let needle = format!("#{tag}");
    let mut removed = false;
    let mut kept: Vec<&str> = Vec::new();
    for part in query.split_whitespace() {
        if part.eq_ignore_ascii_case(&needle) {
            removed = true;
        } else {
            kept.push(part);
        }
    }
    if !removed {
        kept.push(&needle);
    }
    kept.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_or_not_parens_tags_and_dates() {
        let expr = parse("(#Rust OR #DB) \"SQLite vec1\" -pasta since:2026-01-01 until:2026-12-31")
            .unwrap();
        assert_eq!(expr.semantic_query(), "SQLite vec1");
        assert_eq!(expr.positive_tags(), vec!["Rust", "DB"]);

        let mut values = Vec::new();
        let sql = expr.to_sql(&mut values);
        assert!(sql.contains(" OR "));
        assert!(sql.contains(" AND "));
        assert!(sql.contains("NOT "));
        assert!(sql.contains("cms_post_tags"));
        assert!(sql.contains("substr(published_at, 1, 10) >= "));
        assert!(sql.contains("substr(published_at, 1, 10) <= "));

        let mut cvals = Vec::new();
        let csql = expr.to_constraint_sql(&mut cvals);
        assert!(csql.contains("1 = 1"));
        assert!(csql.contains("NOT "));
        assert!(csql.contains("cms_post_tags"));
    }

    #[test]
    fn toggles_tag_in_query_string() {
        assert_eq!(toggle_tag("", "Rust"), "#Rust");
        assert_eq!(toggle_tag("#Rust", "Rust"), "");
        assert_eq!(toggle_tag("vec1 #Rust", "DB"), "vec1 #Rust #DB");
        assert_eq!(toggle_tag("vec1 #Rust #DB", "rust"), "vec1 #DB");
    }
}
