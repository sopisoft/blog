use std::{collections::HashMap, fs, path::PathBuf};

use anyhow::Result;

use super::{Input, compile};
use crate::store::Media;

#[test]
fn retains_inline_and_display_mathml() -> Result<()> {
    let rendered = compile(Input {
        source: "Inline $x^2 / y$\n\n$ sum_(i=1)^n i = (n(n+1))/2 $".into(),
        media: vec![],
        directory: PathBuf::new(),
        overrides: HashMap::new(),
    })?;
    assert!(rendered.html.contains("<math>"), "{}", rendered.html);
    assert!(
        rendered.html.contains("<math display=\"block\">"),
        "{}",
        rendered.html
    );
    assert!(rendered.html.contains("<mfrac>"));
    assert!(rendered.html.contains("<msup>"));
    Ok(())
}

#[test]
fn renders_only_validated_embeds_after_sanitizing_typst_html() -> Result<()> {
    let compile_source = |source: &str| {
        compile(Input {
            source: source.into(),
            media: vec![],
            directory: PathBuf::new(),
            overrides: HashMap::new(),
        })
    };
    let rendered = compile_source(
        r#"#youtube("https://www.youtube.com/watch?t=3&v=jHdMsJ5L-s4")
#tweet("https://twitter.com/example/status/12345")
#html.elem("iframe", attrs: (src: "https://example.invalid/"))"#,
    )?;
    assert!(
        rendered
            .html
            .contains("https://www.youtube-nocookie.com/embed/jHdMsJ5L-s4")
    );
    assert!(
        rendered
            .html
            .contains("https://platform.twitter.com/embed/Tweet.html?id=12345")
    );
    assert!(!rendered.html.contains("example.invalid"));

    let invalid = compile_source(r#"#youtube("https://example.invalid/watch?v=jHdMsJ5L-s4")"#)
        .err()
        .expect("unsupported host must be rejected");
    assert!(invalid.to_string().contains("YouTube"));
    Ok(())
}

#[test]
fn imports_typ_and_bib_files_from_virtual_project() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let lib_id = "1".repeat(32);
    let bib_id = "2".repeat(32);
    fs::write(
        dir.path().join(&lib_id),
        "#let greet(name) = [Hello, #name!]\n",
    )?;
    fs::write(
        dir.path().join(&bib_id),
        "@book{knuth1984,\n  author = {Donald E. Knuth},\n  title = {The TeXbook},\n  year = {1984}\n}\n",
    )?;

    let rendered = compile(Input {
        source: "#import \"lib/utils.typ\": greet\n#greet(\"Typst\") @knuth1984\n#bibliography(\"refs.bib\")\n"
            .into(),
        media: vec![
            Media {
                id: lib_id,
                name: "utils.typ".into(),
                mime: "application/octet-stream".into(),
                path: Some("lib/utils.typ".into()),
            },
            Media {
                id: bib_id,
                name: "refs.bib".into(),
                mime: "application/octet-stream".into(),
                path: Some("refs.bib".into()),
            },
        ],
        directory: dir.path().to_owned(),
        overrides: HashMap::new(),
    })?;
    assert!(rendered.text.contains("Hello, Typst!"), "{}", rendered.text);
    assert!(rendered.text.contains("The TeXbook"), "{}", rendered.text);
    Ok(())
}

#[test]
fn overrides_take_precedence_for_included_typ_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let part_id = "3".repeat(32);
    fs::write(dir.path().join(&part_id), "Saved body\n")?;

    let rendered = compile(Input {
        source: "#include \"section.typ\"\n".into(),
        media: vec![Media {
            id: part_id,
            name: "section.typ".into(),
            mime: "text/plain".into(),
            path: Some("section.typ".into()),
        }],
        directory: dir.path().to_owned(),
        overrides: HashMap::from([("section.typ".into(), "Unsaved draft body\n".into())]),
    })?;
    assert!(
        rendered.text.contains("Unsaved draft body"),
        "{}",
        rendered.text
    );
    assert!(!rendered.text.contains("Saved body"), "{}", rendered.text);
    Ok(())
}
