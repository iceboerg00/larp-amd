//! Host copies of small title buffers made ahead of the draw that needs them
//! (`LARP_BUFFER_AHEAD=1`; off by default until its copies are seen used).
//!
//! A buffer's host copy is made at its first fetch (`crate::shadow::find`), and
//! that fetch happens inside a draw's making on a recording thread: the make
//! is a committed resource's creation, which waits in the kernel (1-20 ms
//! each, bursts of dozens in one frame: the long frames when the camera turns
//! or the world streams in). The title writes a buffer view's record before it
//! draws with it (`descriptor::host` `make_from`, `By::Write`), and 98.9 % of
//! those writes lead the draw by 5 ms or more. So each such write's range is
//! handed to one worker thread (`larp-bufahead`, below normal priority) that
//! calls `crate::shadow::find` for it: the copy is made and stored exactly as
//! the draw's fetch would make it, with no lock of ours held, and the draw
//! finds it made. Two makers of one copy are safe (the table keeps the first
//! stored and lets the other go).
//!
//! Bounds: per frame at most `LARP_BUFFER_AHEAD_FRAME_MB` (32) and
//! `LARP_BUFFER_AHEAD_FRAME_N` (32) copies made; while copies made ahead and
//! not yet drawn pass `LARP_BUFFER_AHEAD_IDLE_MB` (128), nothing more is made
//! (they age out of that account after [`AGE_FRAMES`] frames). A line every
//! 30 s says what was made ahead and how much of it the draws used.
//!
//! After the `LARP_BUFFER_AHEAD` work in a public smoothness patch for larp
//! (`crates/larp-gpu/src/bufahead.rs`, GPL-3.0-or-later; flight F8: committed
//! card makes 17,306 -> 976 a run, 15 ms+ frame jumps 39-79 -> 12.5-14.6 a
//! minute), written for this tree without its report-only instruments.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use crate::shadow::Shadow;

/// On unless `LARP_BUFFER_AHEAD=0` (read once).
#[inline]
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        // Off by default: the first flight here (7 Dec) saw no draw use a copy made ahead
        // (used_by_draws 0, never_drawn 378 in 30 s) while those copies cost upkeep.
        let on = matches!(std::env::var("LARP_BUFFER_AHEAD").unwrap_or_default().trim(), "1" | "on");
        tracing::info!(
            on,
            frame_mb = frame_mb(),
            frame_n = frame_n(),
            idle_mb = idle_mb(),
            "buffer copies: made ahead of the draw by a worker when the title writes a buffer view (LARP_BUFFER_AHEAD)"
        );
        on
    })
}

fn env_u64(var: &str, default: u64) -> u64 {
    std::env::var(var).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}
fn frame_mb() -> u64 {
    static V: OnceLock<u64> = OnceLock::new();
    *V.get_or_init(|| env_u64("LARP_BUFFER_AHEAD_FRAME_MB", 32))
}
fn frame_n() -> u64 {
    static V: OnceLock<u64> = OnceLock::new();
    *V.get_or_init(|| env_u64("LARP_BUFFER_AHEAD_FRAME_N", 32))
}
fn idle_mb() -> u64 {
    static V: OnceLock<u64> = OnceLock::new();
    *V.get_or_init(|| env_u64("LARP_BUFFER_AHEAD_IDLE_MB", 128))
}

/// A range seen again after this long is handed over again (its copy may
/// have been let go, or the memory given to another buffer).
const REHAND_MS: u128 = 2_000;
/// Ranges noted at most (the note is cleared when over).
const MOST_NOTED: usize = 32_768;
/// Hand-overs queued at most (more are dropped).
const MOST_QUEUED: usize = 4_096;
/// A copy made ahead and not drawn this many frames leaves the idle account.
const AGE_FRAMES: u64 = 300;

static HANDED: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static MADE: AtomicU64 = AtomicU64::new(0);
static MADE_BYTES: AtomicU64 = AtomicU64::new(0);
static MADE_NS: AtomicU64 = AtomicU64::new(0);
static FOUND_MADE: AtomicU64 = AtomicU64::new(0);
static SKIPPED: AtomicU64 = AtomicU64::new(0);
static USED: AtomicU64 = AtomicU64::new(0);
static NEVER_DRAWN: AtomicU64 = AtomicU64::new(0);

/// Ranges handed over lately: start -> (end, when).
static NOTED: Mutex<BTreeMap<u64, (u64, Instant)>> = Mutex::new(BTreeMap::new());

/// A copy made ahead, until drawn or aged.
struct Ahead {
    copy: Weak<Shadow>,
    bytes: u64,
    frame: u64,
}
static AHEAD: Mutex<Option<HashMap<usize, Ahead>>> = Mutex::new(None);
/// Bytes of copies made ahead and not drawn yet.
static IDLE_BYTES: AtomicU64 = AtomicU64::new(0);

static QUEUE: Mutex<VecDeque<(u64, u64)>> = Mutex::new(VecDeque::new());
static WAKE: Condvar = Condvar::new();

/// The title wrote a buffer view's record for `[address, address + len)`,
/// left for the draw by its making (cheap when seen lately).
pub(crate) fn written(address: u64, len: u64) {
    if address == 0 || len == 0 || !on() {
        return;
    }
    let now = Instant::now();
    {
        let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(end, first)) = noted.get(&address)
            && end == address + len
            && now.saturating_duration_since(first).as_millis() < REHAND_MS
        {
            return;
        }
        if noted.len() >= MOST_NOTED {
            noted.clear();
        }
        noted.insert(address, (address + len, now));
    }
    HANDED.fetch_add(1, Relaxed);
    start_worker();
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= MOST_QUEUED {
        DROPPED.fetch_add(1, Relaxed);
        return;
    }
    q.push_back((address, len));
    drop(q);
    WAKE.notify_one();
}

/// A draw's fetch found `copy`: a copy made ahead leaves the idle account.
#[inline]
pub(crate) fn drawn(copy: &Arc<Shadow>) {
    if IDLE_BYTES.load(Relaxed) == 0 {
        return;
    }
    let id = Arc::as_ptr(copy) as usize;
    let mut g = AHEAD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(a) = g.as_mut().and_then(|m| m.remove(&id)) {
        drop(g);
        USED.fetch_add(1, Relaxed);
        let _ = IDLE_BYTES.fetch_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(a.bytes)));
    }
}

fn start_worker() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if let Err(e) = std::thread::Builder::new().name("larp-bufahead".into()).spawn(worker) {
            tracing::warn!(error = %e, "LARP_BUFFER_AHEAD: the worker was not started (nothing is made ahead)");
            return;
        }
        let _ = std::thread::Builder::new().name("larp-bufahead-line".into()).spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(30));
                line();
            }
        });
    });
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
    fn GetCurrentThread() -> *mut std::ffi::c_void;
}

fn worker() {
    // THREAD_PRIORITY_BELOW_NORMAL: under the recording threads.
    // SAFETY: the calling thread's pseudo handle.
    unsafe { SetThreadPriority(GetCurrentThread(), -1) };
    let mut frame = 0u64;
    let (mut frame_bytes, mut frame_count) = (0u64, 0u64);
    loop {
        let (address, len) = {
            let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(item) = q.pop_front() {
                    break item;
                }
                q = WAKE.wait_timeout(q, Duration::from_millis(500)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
            }
        };
        let now_frame = crate::frame::current();
        if now_frame != frame {
            (frame, frame_bytes, frame_count) = (now_frame, 0, 0);
            age(now_frame);
        }
        if frame_bytes + len > frame_mb() << 20
            || frame_count >= frame_n()
            || IDLE_BYTES.load(Relaxed) > idle_mb() << 20
        {
            SKIPPED.fetch_add(1, Relaxed);
            continue;
        }
        let began = Instant::now();
        let stored = crate::shadow::stored_here();
        let Some(copy) = crate::shadow::find(address, len) else {
            continue;
        };
        if crate::shadow::stored_here() == stored {
            // Made already (by a draw, or an earlier hand-over).
            FOUND_MADE.fetch_add(1, Relaxed);
            continue;
        }
        MADE.fetch_add(1, Relaxed);
        MADE_BYTES.fetch_add(len, Relaxed);
        MADE_NS.fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
        frame_bytes += len;
        frame_count += 1;
        IDLE_BYTES.fetch_add(len, Relaxed);
        AHEAD
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(Arc::as_ptr(&copy) as usize, Ahead { copy: Arc::downgrade(&copy), bytes: len, frame: now_frame });
    }
}

/// Copies made ahead and not drawn for [`AGE_FRAMES`], or let go: out of the
/// idle account.
fn age(frame: u64) {
    let mut g = AHEAD.lock().unwrap_or_else(|e| e.into_inner());
    let Some(map) = g.as_mut() else { return };
    map.retain(|_, a| {
        let keep = a.copy.strong_count() != 0 && frame.saturating_sub(a.frame) <= AGE_FRAMES;
        if !keep {
            NEVER_DRAWN.fetch_add(1, Relaxed);
            let _ = IDLE_BYTES.fetch_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(a.bytes)));
        }
        keep
    });
}

fn line() {
    let made = MADE.swap(0, Relaxed);
    let handed = HANDED.swap(0, Relaxed);
    if made == 0 && handed == 0 {
        return;
    }
    let ns = MADE_NS.swap(0, Relaxed);
    tracing::info!(
        handed,
        made,
        made_mb = MADE_BYTES.swap(0, Relaxed) >> 20,
        made_ms = ns / 1_000_000,
        found_made = FOUND_MADE.swap(0, Relaxed),
        used_by_draws = USED.swap(0, Relaxed),
        never_drawn = NEVER_DRAWN.swap(0, Relaxed),
        skipped_for_caps = SKIPPED.swap(0, Relaxed),
        queue_drops = DROPPED.swap(0, Relaxed),
        idle_mb = IDLE_BYTES.load(Relaxed) >> 20,
        "buffer copies made ahead, last 30 s (time the draws did not wait)"
    );
}
