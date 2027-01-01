use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::PathBuf,
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use typst::{
    Feature, Library, LibraryExt, World,
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime},
    syntax::{FileId, Source, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};

use crate::{assets::MAX_MEDIA, store::Media};

use super::{BUILTIN_PATH, BUILTIN_SOURCE, ogp::FONTS, packages::PackageStore};

pub struct VirtualFile {
    pub media: Media,
    pub bytes: OnceLock<FileResult<Bytes>>,
}

pub struct ArticleWorld {
    pub source: Source,
    pub directory: PathBuf,
    pub files: HashMap<String, VirtualFile>,
    pub packages: PackageStore,
    pub loaded_bytes: AtomicUsize,
}

impl ArticleWorld {
    fn load(&self, file: &VirtualFile) -> FileResult<Bytes> {
        let path = self.directory.join(&file.media.id);
        let mut bytes = Vec::new();
        File::open(&path)
            .and_then(|file| file.take(MAX_MEDIA as u64 + 1).read_to_end(&mut bytes))
            .map_err(|error| FileError::from_io(error, &path))?;
        if bytes.len() > MAX_MEDIA
            || self
                .loaded_bytes
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |loaded| {
                    let total = loaded + bytes.len();
                    (total <= 24 * 1024 * 1024).then_some(total)
                })
                .is_err()
        {
            return Err(FileError::Other(Some(
                "参照したファイルの合計は24 MiBまでです".into(),
            )));
        }
        Ok(Bytes::new(bytes))
    }
}

impl World for ArticleWorld {
    fn library(&self) -> &LazyHash<Library> {
        static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| {
            LazyHash::new(
                Library::builder()
                    .with_features([Feature::Html].into_iter().collect())
                    .build(),
            )
        });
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
            return Ok(self.source.clone());
        }
        if matches!(id.root(), VirtualRoot::Package(_)) {
            return self.packages.source(id);
        }
        let bytes = self.file(id)?;
        let text = std::str::from_utf8(bytes.as_slice()).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.to_owned()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main() {
            return Ok(Bytes::new(self.source.text().as_bytes().to_vec()));
        }
        if matches!(id.root(), VirtualRoot::Package(_)) {
            return self.packages.file(id);
        }
        if id.vpath().get_without_slash() == BUILTIN_PATH {
            return Ok(Bytes::new(BUILTIN_SOURCE.as_bytes()));
        }
        let file = self
            .files
            .get(id.vpath().get_without_slash())
            .ok_or_else(|| FileError::NotFound(PathBuf::from(id.vpath().get_without_slash())))?;
        file.bytes.get_or_init(|| self.load(file)).clone()
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}
