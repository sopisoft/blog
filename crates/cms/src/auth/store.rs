use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write as _,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use webauthn_rs::prelude::{Passkey, Uuid};

#[derive(Clone, Deserialize, Serialize)]
pub struct Key {
    pub id: Uuid,
    pub credential: Passkey,
    #[serde(default)]
    pub label: Option<String>,
}

impl Key {
    pub fn new(credential: Passkey) -> Self {
        Self {
            id: Uuid::new_v4(),
            credential,
            label: None,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Session {
    pub verified_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Saved {
    pub origin: String,
    pub account_id: Uuid,
    pub keys: Vec<Key>,
    pub sessions: HashMap<String, Session>,
    pub used_enrollments: BTreeSet<String>,
}

pub struct AuthFile(PathBuf);

impl AuthFile {
    pub fn open(path: PathBuf, origin: &str, legacy: &Path) -> Result<(Self, Saved)> {
        let file = Self(path);
        let saved = match File::open(&file.0) {
            Ok(reader) => {
                serde_json::from_reader(reader).context("invalid CMS authentication file")?
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                #[derive(Deserialize)]
                struct Legacy {
                    id: Uuid,
                    keys: Vec<Passkey>,
                }
                let mut saved = Saved {
                    origin: origin.to_owned(),
                    account_id: Uuid::new_v4(),
                    keys: Vec::new(),
                    sessions: HashMap::new(),
                    used_enrollments: BTreeSet::new(),
                };
                match File::open(legacy) {
                    Ok(reader) => {
                        let legacy: Legacy = serde_json::from_reader(reader)
                            .context("invalid legacy CMS passkey file")?;
                        saved.account_id = legacy.id;
                        saved.keys = legacy.keys.into_iter().map(Key::new).collect();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
                if !saved.keys.is_empty() {
                    file.save(&saved)?;
                }
                saved
            }
            Err(error) => return Err(error.into()),
        };
        ensure!(
            saved.origin == origin,
            "the CMS authentication store belongs to another origin; use a separate CMS_AUTH_PATH"
        );
        Ok((file, saved))
    }

    pub fn save(&self, saved: &Saved) -> Result<()> {
        let parent = self
            .0
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(temp.as_file_mut(), saved)?;
        temp.flush()?;
        temp.as_file().sync_all()?;
        temp.persist(&self.0)?;
        Ok(())
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn digest(bytes: impl AsRef<[u8]>) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            write!(&mut hex, "{byte:02x}").unwrap();
            hex
        })
}
