mod embeds;
mod ogp;
mod packages;
mod sanitize;
#[cfg(test)]
mod tests;
mod world;

pub use ogp::{render_ogp, render_site_ogp};

use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{LazyLock, OnceLock, atomic::AtomicUsize},
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};
use typst::{World, WorldExt, diag::SourceDiagnostic, syntax::Source};
use typst_html::{HtmlDocument, HtmlOptions};

use crate::{
    assets::{valid_id, valid_path},
    store::{Article, Media},
};

use sanitize::sanitize_html;
use world::{ArticleWorld, VirtualFile};

pub const BUILTIN_PATH: &str = "builtin.typ";
pub const BUILTIN_SOURCE: &str = include_str!("builtin.typ");
pub const BUILTIN_IMPORT: &str =
    "#import \"/builtin.typ\": youtube, tweet, niconico, iframe, post\n";
const PREAMBLE_LINES: usize = 3;

pub static FINGERPRINT: LazyLock<String> = LazyLock::new(|| {
    let mut hash = Sha256::new();
    for input in [
        include_bytes!("builtin.typ").as_slice(),
        include_bytes!("mod.rs").as_slice(),
        include_bytes!("ogp.rs").as_slice(),
        include_bytes!("packages.rs").as_slice(),
        include_bytes!("sanitize.rs").as_slice(),
        include_bytes!("world.rs").as_slice(),
        include_bytes!("embeds.rs").as_slice(),
        include_bytes!("../../../../Cargo.lock").as_slice(),
    ] {
        hash.update((input.len() as u64).to_le_bytes());
        hash.update(input);
    }
    STANDARD.encode(hash.finalize())
});

#[derive(Deserialize, Serialize)]
pub struct Rendered {
    pub html: String,
    pub text: String,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Input {
    pub(super) source: String,
    pub(super) media: Vec<Media>,
    pub(super) directory: PathBuf,
    #[serde(default)]
    pub(super) overrides: HashMap<String, String>,
}

pub async fn render(article: &Article, directory: &Path) -> Result<Rendered> {
    render_with_overrides(article, directory, HashMap::new()).await
}

pub async fn render_with_overrides(
    article: &Article,
    directory: &Path,
    overrides: HashMap<String, String>,
) -> Result<Rendered> {
    let input = Input {
        source: article.source.clone(),
        media: article.metadata.media.clone(),
        directory: directory.into(),
        overrides,
    };
    // Resolve the running executable at spawn time on Linux. A concurrent
    // cargo build can replace or unlink the file named by current_exe().
    #[cfg(target_os = "linux")]
    let executable = PathBuf::from("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let executable = std::env::current_exe().context("CMS の実行ファイルを特定できませんでした")?;
    let mut command = Command::new(executable)
        .arg("render-article")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("Typst の変換プロセスを起動できませんでした")?;
    let mut stdin = command.stdin.take().unwrap();
    let output = timeout(Duration::from_secs(30), async move {
        stdin.write_all(&serde_json::to_vec(&input)?).await?;
        drop(stdin);
        Ok::<_, anyhow::Error>(command.wait_with_output().await?)
    })
    .await
    .map_err(|_| anyhow::anyhow!("Typst の変換が時間内に完了しませんでした"))??;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub fn worker() -> Result<()> {
    let input = serde_json::from_reader(io::stdin().lock())?;
    let rendered = compile(input)?;
    serde_json::to_writer(io::stdout().lock(), &rendered)?;
    io::stdout().lock().flush()?;
    Ok(())
}

pub(super) fn compile(mut input: Input) -> Result<Rendered> {
    let mut files = HashMap::new();
    let mut ids = HashSet::new();
    let mut images = String::new();
    let mut aliases = String::new();
    for media in input.media {
        let path = media.virtual_path();
        ensure!(
            valid_id(&media.id) && valid_path(&path),
            "ファイルの仮想パスが無効です"
        );
        ids.insert(format!("/media/{}", media.id));
        let quoted = serde_json::to_string(&path)?;
        aliases.push_str(&format!("({quoted}, \"{}\"), ", media.id));
        if media.mime.starts_with("image/") {
            images.push_str(&format!(", \"{}\"", media.id));
        }
        let bytes = match input.overrides.remove(&path) {
            Some(text) => OnceLock::from(Ok(typst::foundations::Bytes::new(text.into_bytes()))),
            None => OnceLock::new(),
        };
        ensure!(
            files.insert(path, VirtualFile { media, bytes }).is_none(),
            "ファイルの仮想パスが重複しています"
        );
    }
    let preamble = format!(
        "#let blog-image(id, alt: \"\") = {{ assert((none{images},).contains(id) and id != none, message: \"添付画像が見つかりません\"); html.elem(\"img\", attrs: (src: \"/media/\" + id, alt: alt)) }}\n#let blog-file(path, label: none) = {{ let alias = ({aliases}).find(pair => pair.at(0) == path); assert(alias != none, message: \"バイナリへの参照が見つかりません\"); link(\"/media/\" + alias.at(1), if label == none {{ path }} else {{ label }}) }}\n"
    );
    let packages_dir = input
        .directory
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("typst-packages"));
    let world = ArticleWorld {
        source: Source::detached(preamble + BUILTIN_IMPORT + &input.source),
        directory: input.directory,
        files,
        packages: packages::package_store(packages_dir),
        loaded_bytes: AtomicUsize::new(0),
    };
    let compiled = typst::compile::<HtmlDocument>(&world);
    let document = compiled
        .output
        .map_err(|errors| diagnostics(&world, errors.iter()))?;
    let warnings: Vec<_> = compiled
        .warnings
        .iter()
        .filter(|warning| {
            warning.message != "html export is under active development and incomplete"
        })
        .collect();
    if !warnings.is_empty() {
        return Err(diagnostics(&world, warnings.into_iter()));
    }
    let output = typst_html::html(&document, &HtmlOptions::default())
        .map_err(|errors| diagnostics(&world, errors.iter()))?;
    ensure!(
        output.len() <= 48 * 1024 * 1024,
        "プレビューする画像の合計が大きすぎます"
    );
    sanitize_html(&world, &ids, &output)
}

fn diagnostics<'a>(
    world: &ArticleWorld,
    entries: impl Iterator<Item = &'a SourceDiagnostic>,
) -> anyhow::Error {
    let messages: Vec<_> = entries
        .map(|entry| {
            if let Some(id) = entry.span.id()
                && let Ok(source) = world.source(id)
                && let Some(range) = world.range(entry.span)
                && let Some((line, column)) = source.lines().byte_to_line_column(range.start)
            {
                if id == world.main() {
                    if line >= PREAMBLE_LINES {
                        return format!(
                            "article.typ:{}:{}: {}",
                            line + 1 - PREAMBLE_LINES,
                            column + 1,
                            entry.message
                        );
                    }
                } else {
                    return format!(
                        "{}:{}:{}: {}",
                        id.vpath().get_without_slash(),
                        line + 1,
                        column + 1,
                        entry.message
                    );
                }
            }
            entry.message.to_string()
        })
        .collect();
    anyhow::anyhow!("{}", messages.join("\n"))
}
