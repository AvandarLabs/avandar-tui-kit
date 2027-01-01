//! Stand-ins for what the lister asks Linux.
//!
//! On a thread where no [`FakeProc`] answers, they ask the real system.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use rustix::process::{Gid, Uid};

thread_local! {
    static ANSWERING: RefCell<Option<FakeProc>> = const { RefCell::new(None) };
}

/// The system as one test wants it.
pub struct FakeProc {
    /// The app's user and its only group, and the owner of the first process.
    pub user: u32,
    /// Every file there is below `/proc`, by its whole path.
    pub files: BTreeMap<PathBuf, String>,
}

impl FakeProc {
    /// Runs `lister` on this thread, and answers what it asks.
    pub fn answer<T>(self, lister: impl FnOnce() -> T) -> T {
        ANSWERING.set(Some(self));
        let list = lister();
        ANSWERING.set(None);
        list
    }

    fn read(&self, file: &Path) -> io::Result<String> {
        let text = self.files.get(file).cloned();
        text.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<_> = self
            .files
            .keys()
            .filter_map(|file| {
                let mut ancestors = file.ancestors();
                ancestors.find(|entry| entry.parent() == Some(directory))
            })
            .map(Path::to_path_buf)
            .collect();
        entries.dedup();
        entries
    }
}

/// Asks the fake of this thread, or the `real` system when there is none.
fn ask<T>(fake: impl FnOnce(&FakeProc) -> T, real: impl FnOnce() -> T) -> T {
    ANSWERING.with_borrow(|answering| answering.as_ref().map_or_else(real, fake))
}

pub fn geteuid() -> Uid {
    ask(|fake| Uid::from_raw(fake.user), rustix::process::geteuid)
}

pub fn getegid() -> Gid {
    ask(|fake| Gid::from_raw(fake.user), rustix::process::getegid)
}

pub fn getgroups() -> rustix::io::Result<Vec<Gid>> {
    ask(|_| Ok(Vec::new()), rustix::process::getgroups)
}

/// The part of [`std::fs`] that the lister uses.
pub mod fs {
    use std::{
        ffi::OsString,
        fs, io,
        os::unix::fs::MetadataExt,
        path::{Path, PathBuf},
    };

    use super::ask;

    pub struct Metadata {
        owner: u32,
    }

    impl Metadata {
        pub const fn uid(&self) -> u32 {
            self.owner
        }
    }

    pub struct DirEntry(PathBuf);

    impl DirEntry {
        pub fn file_name(&self) -> OsString {
            self.0.file_name().unwrap_or_default().to_owned()
        }

        pub fn path(&self) -> PathBuf {
            self.0.clone()
        }
    }

    type Entries = Box<dyn Iterator<Item = io::Result<DirEntry>>>;

    pub fn read(file: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        let file = file.as_ref();
        ask(
            |fake| fake.read(file).map(String::into_bytes),
            || fs::read(file),
        )
    }

    pub fn read_to_string(file: &str) -> io::Result<String> {
        ask(
            |fake| fake.read(Path::new(file)),
            || fs::read_to_string(file),
        )
    }

    /// The lister asks only for the owner of the first process.
    pub fn metadata(directory: &str) -> io::Result<Metadata> {
        ask(
            |fake| Ok(Metadata { owner: fake.user }),
            || {
                let metadata = fs::metadata(directory)?;
                Ok(Metadata {
                    owner: metadata.uid(),
                })
            },
        )
    }

    pub fn read_dir(directory: &str) -> io::Result<Entries> {
        ask(
            |fake| {
                let paths = fake.list(Path::new(directory)).into_iter();
                let entries = paths.map(|path| Ok(DirEntry(path)));
                Ok(Box::new(entries) as Entries)
            },
            || {
                let entries = fs::read_dir(directory)?;
                let entries = entries.map(|entry| Ok(DirEntry(entry?.path())));
                Ok(Box::new(entries) as Entries)
            },
        )
    }
}
