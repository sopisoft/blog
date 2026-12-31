use std::{env, fs, path::Path, process::Stdio};

use anyhow::{Context, Result};
use tempfile::TempDir;
use tokio::process::{Child, Command};

use crate::{
    assets::{valid_id, valid_path},
    render::{BUILTIN_IMPORT, BUILTIN_PATH, BUILTIN_SOURCE},
    store::Media,
};

use super::transform::PREAMBLE;

pub fn prepare(media: &[Media], media_dir: &Path) -> Result<TempDir> {
    let dir = tempfile::tempdir().context("failed to create LSP workspace")?;
    let canonical_media = fs::canonicalize(media_dir).unwrap_or_else(|_| media_dir.to_path_buf());
    for item in media {
        let vpath = item.virtual_path();
        if !valid_id(&item.id) || !valid_path(&vpath) {
            continue;
        }
        let target = canonical_media.join(&item.id);
        if !target.exists() {
            continue;
        }
        let link_path = dir.path().join(&vpath);
        if let Some(parent) = link_path.parent() {
            fs::create_dir_all(parent)?;
        }
        #[cfg(unix)]
        {
            let _ = std::os::unix::fs::symlink(&target, &link_path);
        }
        #[cfg(not(unix))]
        {
            let _ = fs::copy(&target, &link_path);
        }
    }
    fs::write(dir.path().join(BUILTIN_PATH), BUILTIN_SOURCE)?;
    fs::write(
        dir.path().join("main.typ"),
        format!("{PREAMBLE}{BUILTIN_IMPORT}"),
    )?;
    Ok(dir)
}

pub fn spawn_tinymist(workspace: &Path) -> Result<Child> {
    let bin = env::var("TINYMIST_BIN")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "tinymist".into());
    Command::new(&bin)
        .arg("lsp")
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("failed to spawn `{bin} lsp`"))
}

pub fn path_to_file_uri(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = canonical.to_string_lossy();
    let trimmed = path_str.trim_end_matches('/');
    format!("file://{trimmed}")
}
