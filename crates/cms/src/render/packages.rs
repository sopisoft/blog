use std::{
    any::Any,
    io::{self, Read},
    path::PathBuf,
    time::Duration,
};

use typst::{
    diag::{FileError, FileResult},
    foundations::Bytes,
    syntax::{FileId, VirtualRoot},
};
use typst_kit::{
    downloader::Downloader,
    files::{FileLoader, FileStore},
    packages::{FsPackages, SystemPackages, UniversePackages},
};

const USER_AGENT: &str = concat!("blog-cms/", env!("CARGO_PKG_VERSION"));
const DOWNLOAD_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);

struct ReqwestDownloader {
    client: reqwest::blocking::Client,
}

impl ReqwestDownloader {
    fn new() -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(DOWNLOAD_CONNECT_TIMEOUT)
            .timeout(DOWNLOAD_TIMEOUT)
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        Self { client }
    }
}

impl Downloader for ReqwestDownloader {
    fn stream(&self, _key: &dyn Any, url: &str) -> io::Result<(Option<usize>, Box<dyn Read>)> {
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|err| io::Error::other(format!("failed to download {url}: {err}")))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("package resource not found: {url}"),
            ));
        }
        if !status.is_success() {
            return Err(io::Error::other(format!(
                "download failed for {url}: HTTP {status}"
            )));
        }
        let len = response.content_length().map(|n| n as usize);
        Ok((len, Box::new(response)))
    }
}

pub struct PackageLoader {
    packages: SystemPackages,
}

impl PackageLoader {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        let data = FsPackages::system_data();
        let cache = cache_dir
            .map(FsPackages::new)
            .or_else(FsPackages::system_cache);
        let universe = UniversePackages::new(ReqwestDownloader::new());
        Self {
            packages: SystemPackages::from_parts(data, cache, universe),
        }
    }
}

impl FileLoader for PackageLoader {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        match id.root() {
            VirtualRoot::Package(spec) => self.packages.obtain(spec)?.load(id.vpath()),
            VirtualRoot::Project => Err(FileError::AccessDenied),
        }
    }
}

pub type PackageStore = FileStore<PackageLoader>;

pub fn package_store(cache_dir: Option<PathBuf>) -> PackageStore {
    FileStore::new(PackageLoader::new(cache_dir))
}
