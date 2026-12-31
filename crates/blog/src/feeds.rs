use std::fmt::Write;

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use crate::db::{Detail, FeedEntry};

pub fn rss_xml(origin: &str, entries: &[FeedEntry]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n\
         <channel>\n\
         <title>Blog</title>\n",
    );
    let _ = writeln!(xml, "<link>{}/</link>", escape_xml(origin));
    let _ = writeln!(
        xml,
        "<atom:link href=\"{}/rss.xml\" rel=\"self\" type=\"application/rss+xml\"/>",
        escape_xml(origin)
    );
    xml.push_str("<description>Blog</description>\n<language>ja</language>\n");
    for entry in entries {
        let link = post_url(origin, &entry.post.slug);
        xml.push_str("<item>\n");
        let _ = writeln!(xml, "<title>{}</title>", escape_xml(&entry.post.title));
        let _ = writeln!(xml, "<link>{}</link>", escape_xml(&link));
        let _ = writeln!(
            xml,
            "<guid isPermaLink=\"true\">{}</guid>",
            escape_xml(&link)
        );
        if let Some(pub_date) = rfc2822_date(&entry.post.published_at) {
            let _ = writeln!(xml, "<pubDate>{pub_date}</pubDate>");
        }
        let summary = excerpt(&entry.body, 200);
        let _ = writeln!(xml, "<description>{}</description>", escape_xml(&summary));
        for tag in entry.post.display_tags() {
            let _ = writeln!(xml, "<category>{}</category>", escape_xml(&tag));
        }
        xml.push_str("</item>\n");
    }
    xml.push_str("</channel>\n</rss>\n");
    xml
}

pub fn sitemap_xml(origin: &str, entries: &[FeedEntry]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for path in ["/", "/shorts"] {
        let _ = writeln!(xml, "<url><loc>{}{path}</loc></url>", escape_xml(origin));
    }
    for entry in entries {
        let link = post_url(origin, &entry.post.slug);
        let date = entry
            .post
            .published_at
            .get(..10)
            .unwrap_or(&entry.post.published_at);
        let _ = writeln!(
            xml,
            "<url><loc>{}</loc><lastmod>{}</lastmod></url>",
            escape_xml(&link),
            escape_xml(date)
        );
    }
    xml.push_str("</urlset>\n");
    xml
}

pub fn llms_txt(origin: &str, entries: &[FeedEntry]) -> String {
    let mut out = String::from("# Blog\n\n");
    let _ = writeln!(out, "> Personal blog published at {origin}/\n");
    let _ = writeln!(out, "- [RSS Feed]({origin}/rss.xml)");
    let _ = writeln!(out, "- [Sitemap]({origin}/sitemap.xml)\n");

    let articles: Vec<_> = entries.iter().filter(|e| !e.post.is_short()).collect();
    let shorts: Vec<_> = entries.iter().filter(|e| e.post.is_short()).collect();

    if !articles.is_empty() {
        out.push_str("## Articles\n\n");
        for entry in articles {
            write_llms_entry(&mut out, origin, entry);
        }
        out.push('\n');
    }
    if !shorts.is_empty() {
        out.push_str("## Shorts\n\n");
        for entry in shorts {
            write_llms_entry(&mut out, origin, entry);
        }
        out.push('\n');
    }
    out
}

pub fn post_markdown(origin: &str, detail: &Detail) -> String {
    let post = &detail.post;
    let date = post.published_at.get(..10).unwrap_or(&post.published_at);
    let url = post_url(origin, &post.slug);
    let mut out = format!("# {}\n\n", post.title);
    let _ = writeln!(out, "- URL: {url}");
    let _ = writeln!(out, "- Published: {date}");
    let tags = post.display_tags();
    if !tags.is_empty() {
        let _ = writeln!(out, "- Tags: {}", tags.join(", "));
    }
    out.push('\n');
    out.push_str(detail.text.trim());
    out.push('\n');
    out
}

fn write_llms_entry(out: &mut String, origin: &str, entry: &FeedEntry) {
    let md_url = format!("{}.md", post_url(origin, &entry.post.slug));
    let summary = excerpt(&entry.body, 120);
    if summary.is_empty() {
        let _ = writeln!(out, "- [{}]({md_url})", entry.post.title);
    } else {
        let _ = writeln!(out, "- [{}]({md_url}): {summary}", entry.post.title);
    }
}

fn post_url(origin: &str, slug: &str) -> String {
    format!(
        "{origin}/posts/{}",
        utf8_percent_encode(slug, NON_ALPHANUMERIC)
    )
}

pub(crate) fn excerpt(text: &str, max_chars: usize) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn rfc2822_date(iso: &str) -> Option<String> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    let month_name = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .get(month.checked_sub(1)? as usize)?;
    let time = iso
        .get(11..19)
        .filter(|t| t.len() == 8 && t.as_bytes()[2] == b':' && t.as_bytes()[5] == b':')
        .unwrap_or("00:00:00");
    let dow = day_of_week(year, month, day);
    let dow_name = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][dow];
    Some(format!(
        "{dow_name}, {day:02} {month_name} {year:04} {time} +0000"
    ))
}

// Sakamoto's algorithm (0 = Sunday .. 6 = Saturday).
fn day_of_week(year: i32, month: u32, day: u32) -> usize {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    ((y + y / 4 - y / 100 + y / 400 + T[(month - 1) as usize] + day as i32).rem_euclid(7)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Post;

    #[test]
    fn generates_rss_sitemap_and_llms_txt() {
        let entries = vec![
            FeedEntry {
                post: Post {
                    slug: "rust-vec".into(),
                    title: "Rust & SQLite".into(),
                    published_at: "2026-12-30T12:34:56Z".into(),
                    tags: vec!["Rust".into()],
                },
                body: "Vector search with vec1.".into(),
            },
            FeedEntry {
                post: Post {
                    slug: "tip".into(),
                    title: "Quick Tip".into(),
                    published_at: "2026-12-31T00:00:00Z".into(),
                    tags: vec!["short".into(), "SQLite".into()],
                },
                body: "Use WAL mode.".into(),
            },
        ];

        let rss = rss_xml("https://example.com", &entries);
        assert!(rss.contains("<title>Rust &amp; SQLite</title>"));
        assert!(rss.contains("<pubDate>Wed, 30 Dec 2026 12:34:56 +0000</pubDate>"));
        assert!(rss.contains("<category>Rust</category>"));
        assert!(!rss.contains("<category>short</category>"));

        let sitemap = sitemap_xml("https://example.com", &entries);
        assert!(sitemap.contains("<loc>https://example.com/shorts</loc>"));
        assert!(sitemap.contains("<lastmod>2026-12-30</lastmod>"));

        let llms = llms_txt("https://example.com", &entries);
        assert!(llms.contains("## Articles"));
        assert!(llms.contains("## Shorts"));
        assert!(llms.contains("/posts/tip.md"));
    }
}
