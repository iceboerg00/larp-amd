//! A frame cap just under the screen's refresh, so that a screen of
//! variable refresh (G-SYNC, FreeSync) stays in its range: presents go out
//! with tearing allowed and no wait for the refresh (`crate::host`
//! `TEARING`), and a frame faster than the refresh would tear instead of
//! being shown by the screen's own timing.
//!
//! The cap is `refresh - refresh * (refresh / 3600)` frames a second, the
//! refresh being the primary monitor's current mode (240 Hz: 224 fps; 144
//! Hz: 138.24; 120 Hz: 116). `LARP_FRAME_CAP`: `auto` (the default) for
//! that, `off` (or `0`) for none, or a number of frames a second.
//!
//! The cap counts what the screen shows: with frame generation, the
//! title's own frames are capped at the cap over the pictures shown for
//! each (`crate::dlssfg::generated_each` + 1). Where Reflex is on it is
//! Reflex's own limit (`crate::reflex`: NVAPI's `minimumIntervalUs` or
//! Streamline's `frameLimitUs`), which waits before the game's tick and
//! adds no latency; elsewhere the presents are paced here ([`pace`]).

use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The game's monitor's refresh now (`crate::monitor`, else the primary
/// one's), Hz (0: not known).
fn primary_refresh_hz() -> u32 {
    use windows::Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW};
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    let device: Option<Vec<u16>> =
        crate::monitor::chosen().map(|m| m.device.encode_utf16().chain(std::iter::once(0)).collect());
    let name = device.as_ref().map_or(windows::core::PCWSTR::null(), |d| windows::core::PCWSTR(d.as_ptr()));
    // SAFETY: a structure of the size it names; a NUL-ended device name, or
    // none: the primary display's current settings.
    let ok = unsafe { EnumDisplaySettingsW(name, ENUM_CURRENT_SETTINGS, &mut mode) };
    // (0 and 1 are "the hardware's default".)
    if ok.as_bool() && mode.dmDisplayFrequency > 1 { mode.dmDisplayFrequency } else { 0 }
}

/// The formula: `refresh - refresh * (refresh / 3600)`.
fn formula(refresh: f64) -> f64 {
    refresh - refresh * (refresh / 3600.0)
}

/// The cap in frames shown a second (0: none), found once.
pub(crate) fn cap_fps() -> f64 {
    static CAP: OnceLock<f64> = OnceLock::new();
    *CAP.get_or_init(|| {
        let asked = std::env::var("LARP_FRAME_CAP").unwrap_or_default();
        let asked = asked.trim().to_ascii_lowercase();
        let cap = match asked.as_str() {
            "off" | "0" | "none" => {
                tracing::info!("frame cap: off (LARP_FRAME_CAP)");
                0.0
            }
            "" | "auto" => {
                let hz = primary_refresh_hz();
                if hz == 0 {
                    tracing::warn!("frame cap: the primary monitor's refresh is not known; no cap");
                    0.0
                } else {
                    let cap = formula(f64::from(hz));
                    tracing::info!(
                        refresh_hz = hz,
                        cap = format_args!("{cap:.2}"),
                        "frame cap: refresh - refresh x refresh / 3600 frames shown a second, under the primary \
                         monitor's refresh so variable refresh holds (LARP_FRAME_CAP=auto)"
                    );
                    cap
                }
            }
            n => match n.parse::<f64>() {
                Ok(cap) if (10.0..=1000.0).contains(&cap) => {
                    tracing::info!(cap, "frame cap: frames shown a second (LARP_FRAME_CAP)");
                    cap
                }
                _ => {
                    tracing::warn!(value = n, "LARP_FRAME_CAP: auto, off or 10 to 1000; no cap");
                    0.0
                }
            },
        };
        cap
    })
}

/// The pictures the screen shows for each of the title's frames now.
pub(crate) fn shown_each() -> u32 {
    if crate::dlssfg::running().is_some() { crate::dlssfg::generated_each() + 1 } else { 1 }
}

/// The least time between the title's frames, microseconds (0: no cap):
/// what Reflex's limit is given.
pub(crate) fn frame_interval_us() -> u32 {
    let cap = cap_fps();
    if cap <= 0.0 {
        return 0;
    }
    (1_000_000.0 * f64::from(shown_each()) / cap).round() as u32
}

/// The cap as the least time between two pictures shown (microseconds; 0 none).
pub(crate) fn shown_interval_us() -> u32 {
    let cap = cap_fps();
    if cap <= 0.0 {
        return 0;
    }
    (1_000_000.0 / cap).round() as u32
}

/// The least time between two presents (microseconds): with Streamline's
/// frame generation one present is all the pictures of a frame of the
/// title; on the layer's own (NGX, FSR) each picture is a present.
fn present_interval_us(streamline: bool) -> u64 {
    let cap = cap_fps();
    if cap <= 0.0 {
        return 0;
    }
    let each = if streamline { shown_each() } else { 1 };
    (1_000_000.0 * f64::from(each) / cap).round() as u64
}

/// Before a present: waits until the cap allows it, where Reflex does not
/// hold the frames to it already. `streamline`: the present is
/// Streamline's swap chain's (its frame generation's pictures in one).
pub(crate) fn pace(streamline: bool) {
    if crate::reflex::limits() {
        return;
    }
    let interval = present_interval_us(streamline);
    if interval == 0 {
        return;
    }
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let step = Duration::from_micros(interval);
    let due = match *next {
        // Behind by more than a frame (a load, a hitch): start again from now.
        Some(due) if due + step > now => due,
        _ => now,
    };
    if due > now {
        let _zone = larp_tracy::zone!("frame cap: wait");
        // Sleep to about a millisecond and a half short, then spin: the
        // system's sleep is not finer than that.
        let coarse = Duration::from_micros(1500);
        if due - now > coarse {
            std::thread::sleep(due - now - coarse);
        }
        while Instant::now() < due {
            std::hint::spin_loop();
        }
    }
    *next = Some(due + step);
}

#[cfg(test)]
mod tests {
    use super::formula;

    #[test]
    fn the_formula_reads() {
        assert!((formula(240.0) - 224.0).abs() < 1e-9);
        assert!((formula(144.0) - 138.24).abs() < 1e-9);
        assert!((formula(120.0) - 116.0).abs() < 1e-9);
        assert!((formula(60.0) - 59.0).abs() < 1e-9);
    }
}
