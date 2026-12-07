//! A profile of the title's quality options (the menu's "Profile quality
//! options"): each option of Low, Medium, High and Ultra is set to each
//! level in turn, the frame settles, and the frames a second (the title's
//! and those shown, generated ones included) and the card's busy share are
//! measured; one line each in `logs\settings-profile.csv`. The options are
//! set back to what they were after. Which levels change anything on a PC,
//! and what they cost, is what it is for: the title's settings are the
//! console's, and many levels above the console's own were never tried.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::{State, state};

/// How long a level is left to settle (its resources made, the frame
/// steady), then measured.
const SETTLE: Duration = Duration::from_secs(3);
const MEASURE: Duration = Duration::from_secs(4);

static RUNNING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

/// The options of four levels Low to Ultra (not the preset or the profile
/// rows), none a variable fixes.
pub(super) fn quality_options(s: &State) -> Vec<usize> {
    use larp_game::settings::Target;
    (0..s.opts.len())
        .filter(|&i| {
            let d = s.opts[i].def;
            !matches!(d.target, Target::QualityPreset | Target::RtPreset | Target::Profile)
                && d.target.in_block()
                && d.choices.len() == 4
                && ["low", "medium", "high", "ultra"].iter().zip(d.choices).all(|(t, c)| c.text.eq_ignore_ascii_case(t))
                && s.opts[i].env.is_none()
        })
        .collect()
}

/// Starts a profile on a thread of its own (nothing if one runs).
pub(super) fn start() {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    STOP.store(false, Ordering::Release);
    let spawned = std::thread::Builder::new().name("larp settings profile".into()).spawn(|| {
        if let Err(e) = run() {
            tracing::warn!("settings profile: stopped: {e}");
        }
        RUNNING.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
    }
}

/// Asks a running profile to end (its options are set back).
pub(super) fn stop() {
    STOP.store(true, Ordering::Release);
}

/// What a level measured: the title's frames a second, those shown, and
/// the card's busy share (mean of the seconds, NaN where none was said).
fn measure() -> (f64, f64, f64) {
    let (frames, presents, start) = (larp_gpu::frame::current(), larp_gpu::overlay::perf::presents(), Instant::now());
    let mut busy = Vec::new();
    while start.elapsed() < MEASURE && !STOP.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1000));
        let b = larp_gpu::overlay::perf::gpu_busy_percent();
        if b.is_finite() {
            busy.push(f64::from(b));
        }
    }
    let secs = start.elapsed().as_secs_f64().max(0.001);
    let title = (larp_gpu::frame::current() - frames) as f64 / secs;
    let shown = (larp_gpu::overlay::perf::presents() - presents) as f64 / secs;
    let busy = if busy.is_empty() { f64::NAN } else { busy.iter().sum::<f64>() / busy.len() as f64 };
    (title, shown, busy)
}

fn set(o: usize, to: super::Pick) {
    let mut guard = state();
    if let Some(s) = guard.as_mut() {
        super::menu::change(s, o, to);
    }
}

fn run() -> std::io::Result<()> {
    let (options, before): (Vec<(usize, &'static str, &'static str)>, Vec<super::Pick>) = {
        let guard = state();
        let Some(s) = guard.as_ref() else { return Ok(()) };
        let all = quality_options(s);
        (all.iter().map(|&i| (i, s.opts[i].def.key, s.opts[i].def.label)).collect(), all.iter().map(|&i| s.opts[i].wanted).collect())
    };
    std::fs::create_dir_all("logs")?;
    let path = std::path::Path::new("logs").join("settings-profile.csv");
    let mut out = std::fs::File::create(&path)?;
    writeln!(out, "option,label,level,title_fps,shown_fps,title_ms,gpu_busy_percent,change_vs_low_percent,spread_percent")?;
    // Each option's levels are measured twice, Low to Ultra and back (Ultra to Low), and the two
    // averaged: a scene that slowly gets heavier or lighter (streaming, shaders being built, the
    // time of day) then weighs on every level alike. spread_percent: how far the two passes of a
    // level differ, the noise of that row; a change smaller than it says nothing.
    tracing::info!(
        options = options.len(),
        minutes = format_args!("{:.0}", options.len() as f64 * 8.0 * (SETTLE + MEASURE).as_secs_f64() / 60.0),
        file = %path.display(),
        "settings profile: started (each quality option at each level, there and back; stand still, after the shaders are built)"
    );
    let levels = ["low", "medium", "high", "ultra"];
    let order = [0usize, 1, 2, 3, 3, 2, 1, 0];
    'options: for (n, &(o, key, label)) in options.iter().enumerate() {
        // Per level: the title's and shown frames a second and busy share, both passes.
        let mut runs: [Vec<(f64, f64, f64)>; 4] = Default::default();
        for &level in &order {
            if STOP.load(Ordering::Acquire) {
                break 'options;
            }
            set(o, Some(level));
            std::thread::sleep(SETTLE);
            runs[level].push(measure());
        }
        let ms_of = |fps: f64| if fps > 0.0 { 1000.0 / fps } else { f64::NAN };
        let mean = |v: &[(f64, f64, f64)], f: fn(&(f64, f64, f64)) -> f64| v.iter().map(f).sum::<f64>() / v.len().max(1) as f64;
        let low_ms = ms_of(mean(&runs[0], |r| r.0));
        for (level, name) in levels.iter().enumerate() {
            let r = &runs[level];
            let (title, shown, busy) = (mean(r, |r| r.0), mean(r, |r| r.1), mean(r, |r| r.2));
            let ms = ms_of(title);
            let change = (ms / low_ms - 1.0) * 100.0;
            let spread = match r.as_slice() {
                [a, b] => (ms_of(a.0) - ms_of(b.0)).abs() / ms * 100.0,
                _ => f64::NAN,
            };
            writeln!(out, "{key},\"{label}\",{name},{title:.1},{shown:.1},{ms:.2},{busy:.0},{change:+.1},{spread:.1}")?;
        }
        out.flush()?;
        // Back to what it was.
        set(o, before[n]);
        tracing::info!(option = key, done = n + 1, of = options.len(), "settings profile: option measured");
    }
    // Anything left at a level is set back (a stop between levels).
    for (n, &(o, _, _)) in options.iter().enumerate() {
        set(o, before[n]);
    }
    tracing::info!(file = %path.display(), stopped = STOP.load(Ordering::Acquire), "settings profile: ended; options set back");
    Ok(())
}
