//! `.ascribe/preview.json`, where a running preview serves, and
//! `.ascribe/preview.lock`, which says one is running.
//!
//! A preview takes the lock before it renders and holds it until its
//! process ends, so the system lets it go even when the process is killed.
//! Once it's serving, it writes the record: its address, its build, and its
//! process, the fields `.ascribe/dev.json` has for `astro dev`. It removes
//! the record when it's stopped. A second `ascribe preview` of the project
//! finds the lock taken and reads the record instead of serving; a record
//! whose lock nobody holds was left by a preview that didn't stop cleanly,
//! and is replaced. Nothing here connects to the preview (decision #981).
//!
//! On a file system that doesn't support locks, as some network drives
//! and mounted folders don't, the preview goes on without one
//! ([`Claim::Unlocked`]): it can't tell whether another preview is
//! running, and its caller warns that it can't. Any other failure to take
//! the lock stops it.
//!
//! The lock is a file of its own because a lock on Windows keeps other
//! programs from reading the file it's on, and the record is for them to
//! read.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::PreviewError;

/// The record, from the project's root.
pub const RECORD: &str = ".ascribe/preview.json";

/// The lock, from the project's root.
pub const LOCK: &str = ".ascribe/preview.lock";

/// Where the record is written before it's moved into place.
const STAGED: &str = ".ascribe/preview.json.new";

/// How long to wait for a preview that has taken the lock and is still
/// rendering to say where it serves.
const STARTING: Duration = Duration::from_secs(120);

/// How long between two looks at the lock and the record, while waiting.
const POLL: Duration = Duration::from_millis(100);

/// What `.ascribe/preview.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The address it serves at, as a browser opens it:
    /// `http://127.0.0.1:4880/`.
    pub url: String,
    /// The build it shows.
    pub build: String,
    /// Its process.
    pub pid: u32,
}

/// What [`claim`] found.
pub enum Claim {
    /// No preview of the project is running: this one is, now.
    Ours(Held),
    /// A preview of the project is running, and serves where this says.
    Running(Record),
    /// The file system doesn't support locks, so whether a preview of the
    /// project is running can't be told: this one goes on without the lock,
    /// for the reason the error gives.
    Unlocked(Held, io::Error),
}

/// The lock, held by this process for as long as it runs.
pub struct Held {
    /// The project's root.
    root: PathBuf,
    /// The lock's file, locked; none where the file system doesn't support
    /// locks.
    _lock: Option<File>,
}

/// Takes the lock of the project at `root`, or reads the record of the
/// preview that holds it. A preview that holds it and hasn't written its
/// record yet is still rendering: `waiting` is called once, and the record
/// is waited for.
///
/// # Errors
///
/// The lock can't be made or taken, or a preview that holds it doesn't say
/// where it serves within two minutes.
pub fn claim(root: &Path, waiting: &mut dyn FnMut()) -> Result<Claim, PreviewError> {
    claim_with(root, waiting, &|file| file.try_lock())
}

/// [`claim`], taking the lock with `try_lock`, which a test makes fail.
fn claim_with(
    root: &Path,
    waiting: &mut dyn FnMut(),
    try_lock: &dyn Fn(&File) -> Result<(), TryLockError>,
) -> Result<Claim, PreviewError> {
    let deadline = Instant::now() + STARTING;
    let mut said = false;
    loop {
        let file = open_lock(root)?;
        match try_lock(&file) {
            Ok(()) => {
                // A record left by a preview that didn't stop cleanly.
                remove_record(root);
                return Ok(Claim::Ours(Held {
                    root: root.to_owned(),
                    _lock: Some(file),
                }));
            }
            // The record stays: it may be another preview's, and this one
            // replaces it once it's serving.
            Err(TryLockError::Error(e)) if ascribe_emit::locking_unsupported(&e) => {
                let held = Held {
                    root: root.to_owned(),
                    _lock: None,
                };
                return Ok(Claim::Unlocked(held, e));
            }
            Err(TryLockError::WouldBlock) => {
                if let Some(record) = read(root) {
                    return Ok(Claim::Running(record));
                }
                if Instant::now() >= deadline {
                    return Err(PreviewError::Starting);
                }
                if !said {
                    waiting();
                    said = true;
                }
                thread::sleep(POLL);
            }
            Err(TryLockError::Error(e)) => return Err(lock_error(root, &e)),
        }
    }
}

impl Held {
    /// Writes the record, whole: to a file beside it, then moved over it,
    /// so a reader never finds half of one.
    ///
    /// # Errors
    ///
    /// It can't be written.
    pub fn write(&self, record: &Record) -> io::Result<()> {
        let target = self.root.join(RECORD);
        refuse_links(&self.root, RECORD)?;
        refuse_links(&self.root, STAGED)?;
        let staged = self.root.join(STAGED);
        let mut text = serde_json::to_string_pretty(record).map_err(io::Error::other)?;
        text.push('\n');
        // Outside FileSystem: the preview's own record in `.ascribe/`, not a
        // project file.
        fs::write(&staged, text)?;
        fs::rename(&staged, &target)
    }

    /// Removes the record, if it's this process's.
    pub fn remove(&self) {
        if read(&self.root).is_some_and(|r| r.pid == std::process::id()) {
            remove_record(&self.root);
        }
    }
}

/// The record of the project at `root`, if there's one that reads.
pub fn read(root: &Path) -> Option<Record> {
    refuse_links(root, RECORD).ok()?;
    // Outside FileSystem: the preview's own record in `.ascribe/`, not a
    // project file.
    let text = fs::read_to_string(root.join(RECORD)).ok()?;
    serde_json::from_str(&text).ok()
}

fn remove_record(root: &Path) {
    if refuse_links(root, RECORD).is_ok() {
        let _ = fs::remove_file(root.join(RECORD));
    }
}

/// The lock's file, made with `.ascribe/` when there's none.
fn open_lock(root: &Path) -> Result<File, PreviewError> {
    let path = root.join(LOCK);
    refuse_links(root, LOCK).map_err(|e| lock_error(root, &e))?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| lock_error(root, &e))?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| lock_error(root, &e))
}

/// An error when `.ascribe/`, or the file `rel` names in it, is a link: a
/// committed link could lead anywhere, so nothing is written through one.
fn refuse_links(root: &Path, rel: &str) -> io::Result<()> {
    match ascribe_resolve::link_on_the_way(root, Path::new(rel)) {
        Some(link) => Err(io::Error::other(format!(
            "{} is a link; replace it with a folder or a file, or remove it",
            link.display()
        ))),
        None => Ok(()),
    }
}

fn lock_error(root: &Path, e: &io::Error) -> PreviewError {
    PreviewError::Lock {
        path: root.join(LOCK).display().to_string(),
        message: e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn record() -> Record {
        Record {
            url: "http://127.0.0.1:4880/".to_owned(),
            build: "site".to_owned(),
            pid: std::process::id(),
        }
    }

    fn ours(root: &Path) -> Held {
        match claim(root, &mut || panic!("nothing to wait for")).unwrap() {
            Claim::Ours(held) => held,
            Claim::Running(r) => panic!("running: {r:?}"),
            Claim::Unlocked(_, e) => panic!("unlocked: {e}"),
        }
    }

    /// A lock taken on a file system without locks, as CI's all have them.
    fn unsupported(_: &File) -> Result<(), TryLockError> {
        Err(TryLockError::Error(io::Error::from(
            io::ErrorKind::Unsupported,
        )))
    }

    #[test]
    fn without_locks_it_goes_on_and_records_where_it_serves() {
        let dir = tempfile::tempdir().unwrap();
        // Another preview's record, which can't be told from a left one.
        fs::create_dir(dir.path().join(".ascribe")).unwrap();
        fs::write(
            dir.path().join(RECORD),
            r#"{"url":"http://127.0.0.1:1/","build":"site","pid":1}"#,
        )
        .unwrap();
        let claimed = claim_with(
            dir.path(),
            &mut || panic!("nothing to wait for"),
            &unsupported,
        );
        let Ok(Claim::Unlocked(held, e)) = claimed else {
            panic!("it didn't go on without the lock");
        };
        assert_eq!(e.kind(), io::ErrorKind::Unsupported);
        assert!(dir.path().join(RECORD).exists(), "the record was removed");
        held.write(&record()).unwrap();
        assert_eq!(read(dir.path()), Some(record()));
        held.remove();
        assert!(!dir.path().join(RECORD).exists());
    }

    #[test]
    fn another_lock_error_still_stops_it() {
        let dir = tempfile::tempdir().unwrap();
        let denied = |_: &File| {
            Err(TryLockError::Error(io::Error::from(
                io::ErrorKind::PermissionDenied,
            )))
        };
        let claimed = claim_with(dir.path(), &mut || panic!("nothing to wait for"), &denied);
        let Err(e @ PreviewError::Lock { .. }) = claimed else {
            panic!("it went on");
        };
        assert_eq!(ascribe_core::Coded::code(&e), "preview_lock_unavailable");
    }

    #[test]
    fn a_second_claim_reads_the_record_of_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let held = ours(dir.path());
        held.write(&record()).unwrap();
        let text = fs::read_to_string(dir.path().join(RECORD)).unwrap();
        assert_eq!(
            text,
            format!(
                "{{\n  \"url\": \"http://127.0.0.1:4880/\",\n  \"build\": \"site\",\n  \"pid\": {}\n}}\n",
                std::process::id()
            )
        );
        match claim(dir.path(), &mut || panic!("the record is there")).unwrap() {
            Claim::Running(r) => assert_eq!(r, record()),
            Claim::Ours(_) | Claim::Unlocked(..) => panic!("the lock is held"),
        }
        held.remove();
        assert!(!dir.path().join(RECORD).exists());
    }

    #[test]
    fn a_record_nobody_holds_the_lock_of_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".ascribe")).unwrap();
        fs::write(
            dir.path().join(RECORD),
            r#"{"url":"http://127.0.0.1:1/","build":"site","pid":1}"#,
        )
        .unwrap();
        let _held = ours(dir.path());
        assert!(!dir.path().join(RECORD).exists());
    }

    #[test]
    fn a_record_of_another_process_isnt_removed() {
        let dir = tempfile::tempdir().unwrap();
        let held = ours(dir.path());
        held.write(&Record {
            pid: std::process::id().wrapping_add(1),
            ..record()
        })
        .unwrap();
        held.remove();
        assert!(dir.path().join(RECORD).exists());
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(".ascribe")).unwrap();
        let Err(PreviewError::Lock { message, .. }) = claim(dir.path(), &mut || {}) else {
            panic!("the lock was taken through a link");
        };
        assert!(message.contains("is a link"), "{message}");
        assert!(fs::read_dir(elsewhere.path()).unwrap().next().is_none());
    }
}
