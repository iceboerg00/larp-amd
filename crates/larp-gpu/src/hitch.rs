//! Hitches: a time between the title's presents of [`HITCH`] or more is
//! said in the log with what the layer did meanwhile, so that a stutter can
//! be put down to its cause. Parts of the layer that can take the render
//! or a title thread a long while note what they did ([`note`]: a DLSS or
//! frame generation feature made, a pipeline waited for, the title's
//! upscaler context made, its frame reset); a hitch line names the notes
//! made within it, and says plainly when there were none (then the time was
//! the title's own, or the card's, or a stall the layer has no note for).
//!
//! `LARP_HITCH_MS` sets the threshold (100 by default; 0 turns it off).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Notes kept, at most.
const KEPT: usize = 256;

static NOTES: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());
static HITCHES: AtomicU64 = AtomicU64::new(0);

/// The threshold, read once.
fn threshold() -> Option<Duration> {
    static AT: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| {
        let ms = std::env::var("LARP_HITCH_MS").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(100);
        (ms > 0).then(|| Duration::from_millis(ms))
    })
}

/// Notes that the layer did `what` (taking `took`, when known) now.
pub fn note(what: impl Into<String>, took: Option<Duration>) {
    if threshold().is_none() {
        return;
    }
    let mut text = what.into();
    if let Some(t) = took {
        text.push_str(&format!(" ({} ms)", t.as_millis()));
    }
    let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    if notes.len() == KEPT {
        notes.pop_front();
    }
    notes.push_back((Instant::now(), text));
}

/// The present at `now` came `gap` after the one before: a hitch when the
/// gap is at least the threshold. Called by the frame meter.
pub(crate) fn presented(now: Instant, gap: Duration) {
    let Some(at) = threshold() else { return };
    if gap < at {
        return;
    }
    let since = now - gap;
    let what: Vec<String> = {
        let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
        let within: Vec<String> = notes
            .iter()
            .filter(|(t, _)| *t >= since - Duration::from_millis(5))
            .map(|(t, w)| format!("+{} ms {w}", t.saturating_duration_since(since).as_millis()))
            .collect();
        notes.retain(|(t, _)| *t > now);
        within
    };
    let n = HITCHES.fetch_add(1, Relaxed) + 1;
    let frame = crate::frame::current();
    if what.is_empty() {
        tracing::warn!(
            ms = gap.as_millis() as u64,
            frame,
            hitch = n,
            "hitch: no present for this long, and the layer noted nothing it did meanwhile (the title's own work, \
             the card, or loading)"
        );
    } else {
        tracing::warn!(
            ms = gap.as_millis() as u64,
            frame,
            hitch = n,
            "hitch: no present for this long; meanwhile: {}",
            what.join("; ")
        );
    }
}

/// Hitches since the start.
pub fn count() -> u64 {
    HITCHES.load(Relaxed)
}
