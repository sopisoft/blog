use std::{fmt::Write as _, path::PathBuf, sync::LazyLock};

use anyhow::{Result, bail};
use typst::{
    Library, LibraryExt, World,
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime},
    syntax::{FileId, Source},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_kit::fonts::{FontStore, embedded, system};
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

const MAX_TITLE_CHARS: usize = 60;
const MAX_DESC_CHARS: usize = 90;

pub(super) static FONTS: LazyLock<FontStore> = LazyLock::new(|| {
    let mut store = FontStore::new();
    store.extend(system());
    store.extend(embedded());
    store
});

struct OgpWorld {
    source: Source,
}

impl World for OgpWorld {
    fn library(&self) -> &LazyHash<Library> {
        static LIBRARY: LazyLock<LazyHash<Library>> =
            LazyLock::new(|| LazyHash::new(Library::builder().build()));
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        FONTS.book()
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_without_slash(),
            )))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main() {
            Ok(Bytes::new(self.source.text().as_bytes().to_vec()))
        } else {
            Err(FileError::NotFound(PathBuf::from(
                id.vpath().get_without_slash(),
            )))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

pub fn render_site_ogp() -> Result<Vec<u8>> {
    render_ogp("Blog", Some("Personal notes & articles"), None, &[])
}

pub fn render_ogp(
    title: &str,
    description: Option<&str>,
    date: Option<&str>,
    tags: &[String],
) -> Result<Vec<u8>> {
    let source_text = build_template(title, description, date, tags);
    let world = OgpWorld {
        source: Source::detached(source_text),
    };
    let document = match typst::compile::<PagedDocument>(&world).output {
        Ok(doc) => doc,
        Err(errors) => {
            let messages: Vec<_> = errors.into_iter().map(|e| e.message.to_string()).collect();
            bail!("OGP Typst compile failed: {}", messages.join("; "));
        }
    };
    let Some(page) = document.pages().first() else {
        bail!("OGP Typst document produced no pages");
    };
    let pixmap = typst_render::render(page, &RenderOptions::default());
    Ok(pixmap.encode_png()?)
}

fn build_template(
    title: &str,
    description: Option<&str>,
    date: Option<&str>,
    tags: &[String],
) -> String {
    let title = truncate_chars(title, MAX_TITLE_CHARS);
    let desc = description
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| truncate_chars(d, MAX_DESC_CHARS));
    let title_chars = title.chars().count();
    let title_size = if title_chars <= 22 {
        32
    } else if title_chars <= 42 {
        27
    } else {
        23
    };
    let is_short = tags.iter().any(|t| t.eq_ignore_ascii_case("short"));
    let kind_label = if date.is_none() {
        "BLOG"
    } else if is_short {
        "SHORT"
    } else {
        "ARTICLE"
    };
    let visible_tags: Vec<&str> = tags
        .iter()
        .map(String::as_str)
        .filter(|t| !t.eq_ignore_ascii_case("short"))
        .take(4)
        .collect();
    let date_block = match date.and_then(|d| d.get(..10)) {
        Some(d) => format!(
            r##"box(inset: (x: 10pt, y: 4pt), radius: 999pt, fill: rgb("#f4f4f5"))[#text(size: 10.5pt, fill: rgb("#52525b"))[{}]]"##,
            escape_typst(d)
        ),
        None => "[]".into(),
    };
    let desc_block = match desc {
        Some(ref text) => format!(
            r##"
        #v(10pt)
        #par(leading: 0.7em)[#text(size: 12.5pt, fill: rgb("#52525b"))[{}]]"##,
            escape_typst(text)
        ),
        None => String::new(),
    };

    let mut out = String::new();
    let _ = writeln!(
        out,
        r##"#set page(width: 600pt, height: 315pt, margin: 18pt, fill: rgb("#f4f4f5"))
#set text(
  font: ("Noto Sans CJK JP", "Hiragino Sans", "IPAPGothic", "WenQuanYi Zen Hei", "DejaVu Sans", "Libertinus Serif"),
  fill: rgb("#111111"),
  lang: "ja",
)
#block(
  width: 100%,
  height: 100%,
  radius: 14pt,
  clip: true,
  fill: rgb("#ffffff"),
  stroke: (thickness: 1pt, paint: rgb("#e4e4e7")),
)[
  #block(width: 100%, height: 4pt, fill: rgb("#111111"))
  #block(width: 100%, height: 1fr, inset: (x: 34pt, top: 24pt, bottom: 24pt))[
    #grid(
      rows: (auto, 1fr, auto),
      row-gutter: 12pt,
      grid(
        columns: (1fr, auto),
        align: (left + horizon, right + horizon),
        stack(dir: ltr, spacing: 8pt,
          box(width: 12pt, height: 12pt, radius: 3pt, fill: rgb("#111111")),
          text(size: 14pt, weight: "bold", tracking: -0.04em)[Blog],
        ),
        {date_block},
      ),
      align(left + horizon)[
        #par(leading: 0.6em)[
          #text(size: {title_size}pt, weight: "bold", tracking: -0.02em)[{}]
        ]{desc_block}
      ],
      stack(dir: ttb, spacing: 12pt,
        line(length: 100%, stroke: (thickness: 0.75pt, paint: rgb("#e4e4e7"))),
        grid(
          columns: (1fr, auto),
          align: (left + horizon, right + horizon),
          stack(dir: ltr, spacing: 7pt,"##,
        escape_typst(&title),
    );
    for tag in visible_tags {
        let _ = writeln!(
            out,
            r##"            box(
              inset: (x: 9pt, y: 4pt),
              radius: 999pt,
              fill: rgb("#f4f4f5"),
              stroke: (thickness: 0.75pt, paint: rgb("#e4e4e7")),
            )[#text(size: 10pt, fill: rgb("#3f3f46"))[\#{}]], "##,
            escape_typst(tag),
        );
    }
    let _ = writeln!(
        out,
        r##"          ),
          text(size: 9.5pt, weight: "bold", tracking: 0.14em, fill: rgb("#71717a"))[{kind_label}],
        ),
      ),
    )
  ]
]"##,
    );
    out
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let normalized = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn escape_typst(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '#' | '$' | '[' | ']' | '*' | '_' | '`' | '<' | '>' | '@' | '~' | '"' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_1200x630_png_and_truncates_long_title() {
        let long_title = "非常に長い日本語の記事タイトルが入力された場合でもレイアウトが崩れずに省略記号で綺麗に収まることを確認するテストタイトルです";
        assert!(truncate_chars(long_title, MAX_TITLE_CHARS).ends_with('…'));
        assert_eq!(
            truncate_chars(long_title, MAX_TITLE_CHARS).chars().count(),
            MAX_TITLE_CHARS + 1
        );

        let png = render_ogp(
            long_title,
            Some("カスタムの og:description テキストが OGP カードにも収まることを確認します。"),
            Some("2026-12-31T00:00:00Z"),
            &["Rust".into(), "SQLite".into(), "short".into()],
        )
        .unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (1200, 630));
    }
}
