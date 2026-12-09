//! The menu pointer: the wheel: the D-pad's step in the focused list, a panel's scroll.

use super::*;

/// The step message's class (`.rdata`): slot 0 IsA (`0x2a543b0`), slot 1
/// its type (`0x2a543f0`, through `0x2a299a0` = `[0x6969c18]`).
pub(super) const STEP_MESSAGE_VTABLE: usize = 0x0631_79f0;
pub(super) const STEP_MESSAGE_SLOTS: [usize; 2] = [0x02a5_43b0, 0x02a5_43f0];
pub(super) const WHEEL_NOTCH: i32 = 120;

pub(super) static WHEELS: AtomicU64 = AtomicU64::new(0);
/// Wheel notches the title's step moved the focus by; wheel batches that moved nothing (list end).
pub(super) static WHEEL_LIST_STEPS: AtomicU64 = AtomicU64::new(0);
pub(super) static WHEEL_LIST_ENDS: AtomicU64 = AtomicU64::new(0);

/// larp-amd: the wheel scrolls a list's page and leaves the focus where it is
/// (the hover then takes the row that came under the mouse), as on PC. The
/// title's "bring into view" (`0x2a28b90(container, item, animate)`: the
/// item's own update `0x2a28fc0`, then the container's `vt+0x2b8`; what the
/// D-pad's step calls with `r8b = 1` at `0x2330521`) is given the row just
/// past the visible edge. `LARP_MENU_WHEEL=focus` keeps the D-pad step.
pub(super) const BRING_INTO_VIEW: usize = 0x02a2_8b90;
pub(super) const BRING_INTO_VIEW_CODE: [u8; 13] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xcf, 0x48, 0x89, 0xd6];
pub(super) static BRING_OK: AtomicBool = AtomicBool::new(false);
/// Rows one notch scrolls.
pub(super) const ROWS_PER_NOTCH: usize = 2;
pub(super) static WHEEL_PAGE_SCROLLS: AtomicU64 = AtomicU64::new(0);

/// `a` cut to `b` (`[x, y, w, h]`); `a` itself when they do not meet or `b` is not a rect.
pub(super) fn clip_rect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    if !(b[2] > 0.0 && b[3] > 0.0) {
        return a;
    }
    let (x0, y0) = (a[0].max(b[0]), a[1].max(b[1]));
    let (x1, y1) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    if x1 > x0 && y1 > y0 { [x0, y0, x1 - x0, y1 - y0] } else { a }
}

/// What the wheel and clicks did, for a test run: `logs/menu_pointer.txt` (first 200 lines).
pub(super) fn wheel_note(text: &str) {
    use std::io::Write;
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) >= 200 {
        return;
    }
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.parent()?.join("logs"))) else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("menu_pointer.txt")) {
        let _ = writeln!(f, "{text}");
    }
}

pub(super) fn wheel_scrolls_pages() -> bool {
    // The D-pad step (the selection moves and the list follows it) is the default;
    // `LARP_MENU_WHEEL=page` scrolls the page and leaves the selection.
    static PAGE: LazyLock<bool> = LazyLock::new(|| std::env::var_os("LARP_MENU_WHEEL").is_some_and(|v| v == "page"));
    *PAGE && BRING_OK.load(Ordering::Relaxed)
}

/// The row to bring into view for `notches` (+ up, - down): among `rows` (one
/// list's items, any order, `rect` = `[x, y, w, h]`), the one `ROWS_PER_NOTCH`
/// per notch past the first (up) or last (down) row wholly inside `view`.
/// `None` when no built row lies past that edge.
pub(super) fn page_target(rows: &[(u64, [f32; 4])], view: [f32; 4], notches: i32) -> Option<u64> {
    if notches == 0 || rows.is_empty() {
        return None;
    }
    let mut sorted: Vec<&(u64, [f32; 4])> = rows.iter().filter(|(_, r)| r[3] > 0.0 && r[1].is_finite()).collect();
    sorted.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    let eps = 0.5;
    let inside = |r: &[f32; 4]| r[1] >= view[1] - eps && r[1] + r[3] <= view[1] + view[3] + eps;
    let first = sorted.iter().position(|(_, r)| inside(r))?;
    let last = sorted.iter().rposition(|(_, r)| inside(r))?;
    let n = notches.unsigned_abs() as usize * ROWS_PER_NOTCH;
    let at = if notches > 0 {
        (first > 0).then(|| first.saturating_sub(n))?
    } else {
        (last + 1 < sorted.len()).then(|| (last + n).min(sorted.len() - 1))?
    };
    Some(sorted[at].0)
}

pub(super) static WHEEL_REST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// The title's step message (class `0x63179f0`), laid out as the
/// navigation's handler `0x18601e0` builds it on its stack: vtable, a zero
/// dword at `+8`, a zero byte at `+0xc`, `dx`/`dy` bytes at `+0x10`/`+0x11`.
/// The tail is zeroed room (nothing past `+0x11` was seen read).
#[repr(C, align(16))]
#[allow(dead_code)] // the fields are read by the title's code, not ours
pub(super) struct StepMessage {
    pub(super) vtable: u64,
    pub(super) zero: u32,
    pub(super) flag: u8,
    pub(super) pad: [u8; 3],
    pub(super) dx: i8,
    pub(super) dy: i8,
    pub(super) tail: [u8; 0x2e],
}

/// The title's D-pad step in `nav` (`0x232fe90`, see [`NAV_STEP`]): 2 when
/// the focus moved (and the list scrolled with it), 0/1 when it did not.
///
/// # Safety
/// The UI's owner thread (the frame look), a live nav, the calls' bytes and
/// the message class matched at install.
pub(super) unsafe fn nav_step(base: usize, nav: u64, dx: i8, dy: i8) -> u32 {
    // SAFETY: every address here is `nav` (the caller's promise) or read out of it through the
    // checked `rd`, on the UI's owner thread (the title's own call or its per-frame update), and
    // the title's functions at `base`, whose bytes matched at install.
    unsafe {
        if !is_nav(base, nav) {
            return 0;
        }
        let message = StepMessage {
            vtable: (base + STEP_MESSAGE_VTABLE) as u64,
            zero: 0,
            flag: 0,
            pad: [0; 3],
            dx,
            dy,
            tail: [0; 0x2e],
        };
        type StepFn = unsafe extern "C" fn(u64, *const StepMessage) -> u32;
        // SAFETY: the caller's promise; the message lives across the call.
        std::mem::transmute::<usize, StepFn>(base + NAV_STEP)(nav, &message)
    }
}

/// The step a wheel notch takes in a leaf nav: up = back one row, down =
/// one row on (`dy`); a list with only a column index (`+0x19c` set,
/// `+0x1a0` = -1) is horizontal and steps by `dx`. The step's own pairing
/// (`0x232ffc0` -> `0x230b9f0`): `dx` with `+0x19c`, `dy` with `+0x1a0`;
/// the Settings list reads `-1, row` there (`leaf_grid` lines).
pub(super) fn wheel_direction(column: i32, row: i32, notch_up: bool) -> (i8, i8) {
    let step = if notch_up { -1 } else { 1 };
    if row == -1 && column != -1 { (step, 0) } else { (0, step) }
}

/// Stick deflection per wheel notch handed to the panel: the panel moves by
/// its own speed (`0x232d1c0`: speed `[0x1a326f0(+0xa0)]` times the frame time
/// times the deflection), so one notch = 8 frames' worth of the right stick
/// pushed all the way.
pub(super) const WHEEL_PANEL_STICK: f32 = 8.0;
pub(super) static WHEEL_PANEL_SCROLLS: AtomicU64 = AtomicU64::new(0);

pub(super) const SECONDARY_SCROLL_HANDLER_CODE: [u8; 16] =
    [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x38, 0x48, 0x8b, 0x02, 0x48, 0x8d, 0x5c, 0x24];
pub(super) const SECONDARY_SCROLL_SPEED: usize = 0x0232_d1c0;
pub(super) const SECONDARY_SCROLL_SPEED_CODE: [u8; 16] =
    [0x56, 0x48, 0x83, 0xec, 0x50, 0xc5, 0x78, 0x29, 0x44, 0x24, 0x40, 0xc5, 0xf8, 0x29, 0x7c, 0x24];
pub(super) const ANALOG_SECONDARY_TYPE_READ: usize = 0x02a4_f500;
pub(super) const ANALOG_SECONDARY_TYPE_READ_CODE: [u8; 9] = [0x8b, 0x05, 0x52, 0xa7, 0xf1, 0x03, 0x89, 0x01, 0xc3];
pub(super) const ANALOG_SECONDARY_TYPE_ID: usize = 0x0696_9c58;
pub(super) const ANALOG_SECONDARY_TYPE_VALUE: u32 = 0xe68e_3e29;
/// Widgets walked at most when looking for the panel under the mouse.
pub(super) const PANEL_WALK_MAX: usize = 4096;

/// The `uiScreenSecondaryScrollBehavior` of the smallest visible widget of
/// the screen (`top`'s tree, hidden branches skipped) whose rect holds `p`:
/// (behaviour, widget, rect).
///
/// # Safety
/// The UI's owner thread (the frame look), the calls' bytes matched at install.
pub(super) unsafe fn secondary_scroll_at(base: usize, top: u64, p: [f32; 2]) -> Option<(u64, u64, [f32; 4])> {
    // SAFETY: every address here is `top` (the caller's promise) or read out of it through the
    // checked `rd`, on the UI's owner thread (the title's own call or its per-frame update), and
    // the title's functions at `base`, whose bytes matched at install.
    unsafe {
        let s = SECTIONS.get()?;
        let mut best: Option<(u64, u64, [f32; 4])> = None;
        let mut stack = vec![top];
        let mut walked = 0usize;
        while let Some(w) = stack.pop() {
            walked += 1;
            // The UI's root itself is not tested (only what hangs from it).
            if walked > PANEL_WALK_MAX || (w != top && !widget_visible(w)) || !is_widget(w) {
                continue;
            }
            if let Some(list) = behaviour_list(s, w) {
                let panel = list.into_iter().find(|&b| {
                    heap_object(s, b, SECONDARY_SCROLL_BYTES)
                        // SAFETY: checked first; a behaviour starts with its vtable.
                        && rd::<u64>(b) == (base + SECONDARY_SCROLL_VTABLE) as u64
                });
                if let Some(b) = panel {
                    // SAFETY: the caller's promise; a visible widget.
                    let r = widget_rect(base, w);
                    let area = |r: &[f32; 4]| r[2] * r[3];
                    if contains(&r, p) && best.as_ref().is_none_or(|(_, _, br)| area(&r) < area(br)) {
                        best = Some((b, w, r));
                    }
                }
            }
            // SAFETY: the caller's promise; a visible widget.
            stack.extend(widget_children(base, w));
        }
        best
    }
}
/// Wheel notches not yet applied (+ up, - down).
pub(super) static WHEEL_STEPS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

#[cfg(test)]
mod page_tests {
    use super::*;

    fn rows(n: usize) -> Vec<(u64, [f32; 4])> {
        (0..n).map(|i| (i as u64 + 1, [0.0, i as f32 * 10.0, 100.0, 10.0])).collect()
    }

    #[test]
    fn a_notch_brings_the_rows_past_the_visible_edge() {
        // Rows at index 3..=7 (y 30..80; ids 4..=8) are in view.
        let view = [0.0, 30.0, 100.0, 50.0];
        let all = rows(12);
        assert_eq!(page_target(&all, view, -1), Some(8 + ROWS_PER_NOTCH as u64), "down: past the last visible");
        assert_eq!(page_target(&all, view, 1), Some(4 - ROWS_PER_NOTCH as u64), "up: before the first visible");
        assert_eq!(page_target(&all, view, -20), Some(12), "clamped to the last built row");
        // At the top nothing goes up; at the built end nothing goes down.
        assert_eq!(page_target(&all, [0.0, 0.0, 100.0, 50.0], 1), None);
        assert_eq!(page_target(&rows(8), view, -1), None);
    }
}
