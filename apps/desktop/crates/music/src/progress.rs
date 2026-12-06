//! How far a library scan has got, and whether it should still be running.
//!
//! A scan runs on worker threads with no channel back to the app, so the count lives in atomics
//! a reader can sample whenever it repaints. The same atomics carry the other direction: a scan
//! holds a generation, and anything that bumps the generation is telling the scan to stop, which
//! is what removing a folder mid-scan does. A second scan starting cancels the first for free.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

/// The scan allowed to run. A guard whose id no longer matches has been cancelled.
static CURRENT: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
static WALKING: AtomicBool = AtomicBool::new(true);
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
static FOUND: AtomicUsize = AtomicUsize::new(0);
static READ: AtomicUsize = AtomicUsize::new(0);
/// The folders the running scan covers, each with its own count, so every folder can show how
/// far it has got.
static ROOTS: RwLock<Vec<Arc<Root>>> = RwLock::new(Vec::new());

/// One folder of a scan: like the scan's own count, but only the entries under its path.
struct Root {
    path: PathBuf,
    found: AtomicUsize,
    read: AtomicUsize,
    walked: AtomicBool,
}

/// A scan in flight. While `walking`, `found` is what the walk has turned up so far and there is
/// no total to measure against; afterwards it is the total and `read` climbs towards it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub read: usize,
    pub found: usize,
    pub walking: bool,
}

impl Progress {
    /// How far along, once the walk has settled on a total.
    pub fn percent(&self) -> Option<u8> {
        match (self.walking, self.found) {
            (false, found) if found > 0 => Some(((self.read.min(found) * 100) / found) as u8),
            _ => None,
        }
    }
}

/// The scan running right now, if one is.
pub fn scanning() -> Option<Progress> {
    RUNNING.load(Ordering::Relaxed).then(|| Progress {
        read: READ.load(Ordering::Relaxed),
        found: FOUND.load(Ordering::Relaxed),
        walking: WALKING.load(Ordering::Relaxed),
    })
}

/// How far the running scan has got with the folder `root`, or `None` when no scan runs or it
/// does not cover that folder. It counts as walking until its own walk is over.
pub fn folder(root: &Path) -> Option<Progress> {
    if !RUNNING.load(Ordering::Relaxed) {
        return None;
    }
    let roots = ROOTS.read().ok()?;
    let root = roots.iter().find(|known| known.path == root)?;
    Some(Progress {
        read: root.read.load(Ordering::Relaxed),
        found: root.found.load(Ordering::Relaxed),
        walking: !root.walked.load(Ordering::Relaxed),
    })
}

/// Stops whatever is scanning, as soon as it next looks. A scan that never started is left
/// alone, so nothing later reads as interrupted when it was not.
pub fn cancel() {
    CURRENT.fetch_add(1, Ordering::Relaxed);
    if RUNNING.swap(false, Ordering::Relaxed) {
        INTERRUPTED.store(true, Ordering::Relaxed);
    }
}

/// Whether the last scan was cut short rather than finished, which is how a caller knows not to
/// report how long it took.
pub fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::Relaxed)
}

/// Marks a scan of `roots` as running until the returned guard is dropped, which happens however
/// the scan ends, panic included.
pub(crate) fn start(roots: &[PathBuf]) -> Scan {
    let id = CURRENT.fetch_add(1, Ordering::Relaxed) + 1;
    let roots: Vec<Arc<Root>> = roots
        .iter()
        .map(|path| {
            Arc::new(Root {
                path: path.clone(),
                found: AtomicUsize::new(0),
                read: AtomicUsize::new(0),
                walked: AtomicBool::new(false),
            })
        })
        .collect();
    if let Ok(mut shared) = ROOTS.write() {
        shared.clone_from(&roots);
    }
    FOUND.store(0, Ordering::Relaxed);
    READ.store(0, Ordering::Relaxed);
    WALKING.store(true, Ordering::Relaxed);
    INTERRUPTED.store(false, Ordering::Relaxed);
    RUNNING.store(true, Ordering::Relaxed);
    Scan { id, roots }
}

pub(crate) struct Scan {
    id: u64,
    /// The scan's folders, held here too so a read finds its folder without a lock.
    roots: Vec<Arc<Root>>,
}

impl Scan {
    /// Whether this scan is still the one that should be running. Every loop long enough to be
    /// worth stopping asks between items.
    pub fn live(&self) -> bool {
        CURRENT.load(Ordering::Relaxed) == self.id
    }

    /// How much the walk has turned up so far. A network share can spend a minute here, so the
    /// count moves rather than leaving the screen on a bare caption.
    pub fn walking(&self, entries: usize) {
        FOUND.store(entries, Ordering::Relaxed);
    }

    /// The walk is over and this is the total to count against.
    pub fn found(&self, entries: usize) {
        FOUND.store(entries, Ordering::Relaxed);
        WALKING.store(false, Ordering::Relaxed);
    }

    /// The walk of the scan's `index`th folder is over, having turned up `entries` under it.
    pub fn walked(&self, index: usize, entries: usize) {
        if let Some(root) = self.roots.get(index) {
            root.found.store(entries, Ordering::Relaxed);
            root.walked.store(true, Ordering::Relaxed);
        }
    }

    /// One more entry read, the one at `path`, from whichever worker thread read it. It counts
    /// towards the folder it lies in as well as the whole scan.
    pub fn read(&self, path: &Path) {
        READ.fetch_add(1, Ordering::Relaxed);
        if let Some(root) = self.roots.iter().find(|root| path.starts_with(&root.path)) {
            root.read.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        if self.live() {
            RUNNING.store(false, Ordering::Relaxed);
        }
    }
}
