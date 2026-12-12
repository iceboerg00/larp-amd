// Mouse port from VGLALALA/vodka-rdna v1.2.1 (Darner), GPL-3.0. Adapted for larp-amd 4.6.1.
//! The mouse on the title's menus and map, ported from Darner's
//! `gameinput.rs` (v2026.12.04.01): the system cursor shows and points.
//!
//! On a menu the item under the cursor is selected (`mousehook`'s screen
//! hook). Shops use explicit keyboard or controller confirmation. Elsewhere
//! left click is A. Right click is B, the wheel the d-pad's up and
//! down, the side buttons the shoulders. On the map the cursor is the map's
//! own: dragging with the left (or middle) button pans it 1:1, the wheel
//! zooms about the cursor, a left double-click is A (a waypoint), right
//! click B, a middle click X.
//!
//! The window's thread feeds it (`window_message`), the poll takes the pad
//! it makes (`pad`), the title's map and menu threads take the cursor, drag
//! and zoom (`mousehook`).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::{A, B, DOWN, LEFT_SHOULDER, PadState, RIGHT_SHOULDER, UP, X};

/// What the mouse is for now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiMode {
    /// The world (or F10, or no hooks): not the menus'.
    #[default]
    None,
    Menu,
    Shop,
    Map,
}

/// Keep a shop's confirmation dialog protected, without changing unrelated modals.
pub(crate) fn menu_mode(cause: Option<&str>) -> UiMode {
    match cause {
        Some("hud_shop_menu") => UiMode::Shop,
        Some("modal") if lock(&UI).mode == UiMode::Shop => UiMode::Shop,
        Some(_) => UiMode::Menu,
        None => UiMode::None,
    }
}

/// Drag past this (squared pixels) before the map pans.
const DRAG_THRESHOLD_SQ: i32 = 16;
/// Client-pixel motion squared required on the open map before mouse takes over the map cursor
/// (ignores stationary/synthetic `WM_MOUSEMOVE` messages when a gamepad user opens the map).
const MAP_CURSOR_ACTIVATE_SQ: i32 = 4;
/// How long a click's button is pressed.
const PULSE: Duration = Duration::from_millis(80);
/// A wheel notch on a menu: pressed this long, then let go this long.
const WHEEL_PULSE: Duration = Duration::from_millis(70);
const WHEEL_GAP: Duration = Duration::from_millis(40);

/// One drag step since the map last took one: where the cursor was and is
/// (normalized to the client area), and by how many pixels it moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragStep {
    pub prev_norm: [f32; 2],
    pub cur_norm: [f32; 2],
    pub dx_px: i32,
    pub dy_px: i32,
}

static CURSOR_X: AtomicU32 = AtomicU32::new(0x3f00_0000);
static CURSOR_Y: AtomicU32 = AtomicU32::new(0x3f00_0000);
static HOVER_SEQ: AtomicU64 = AtomicU64::new(0);
static HOVER_TAKEN: AtomicU64 = AtomicU64::new(0);
static MAP_CURSOR_ACTIVE: AtomicBool = AtomicBool::new(false);
static ZOOM_WHEEL: AtomicI32 = AtomicI32::new(0);
static DRAG: Mutex<Option<DragStep>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The cursor, normalized to the client area (0..1 each way).
pub fn cursor_norm() -> [f32; 2] {
    [
        f32::from_bits(CURSOR_X.load(Ordering::Relaxed)),
        f32::from_bits(CURSOR_Y.load(Ordering::Relaxed)),
    ]
}

/// The cursor, if it moved since a menu last took it.
pub fn take_hover_if_moved() -> Option<[f32; 2]> {
    let seq = HOVER_SEQ.load(Ordering::Acquire);
    (HOVER_TAKEN.swap(seq, Ordering::AcqRel) != seq).then(cursor_norm)
}

/// The map's cursor follows the mouse (it moved, clicked or scrolled on the map).
pub fn map_cursor_active() -> bool {
    MAP_CURSOR_ACTIVE.load(Ordering::Relaxed)
}

pub fn set_map_cursor_active(on: bool) {
    MAP_CURSOR_ACTIVE.store(on, Ordering::Relaxed);
}

/// The wheel's delta on the map since it was last taken (positive: in).
pub fn take_zoom_wheel() -> i32 {
    ZOOM_WHEEL.swap(0, Ordering::AcqRel)
}

/// The drag since it was last taken.
pub fn take_drag() -> Option<DragStep> {
    lock(&DRAG).take()
}

fn clear_map_inputs() {
    ZOOM_WHEEL.store(0, Ordering::Relaxed);
    *lock(&DRAG) = None;
}

/// Real host gamepad input arrived: yield the map cursor back to the controller
/// immediately so a resting Windows cursor never blocks gamepad map navigation.
pub(crate) fn on_pad_activity() {
    let was_cursor = MAP_CURSOR_ACTIVE.swap(false, Ordering::Relaxed);
    let had_wheel = ZOOM_WHEEL.swap(0, Ordering::Relaxed) != 0;
    if !was_cursor && !had_wheel {
        return;
    }
    let mut ui = lock(&UI);
    let mode = ui.mode;
    *ui = Ui {
        mode,
        ..Default::default()
    };
    *lock(&DRAG) = None;
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    down: bool,
    origin: (i32, i32),
    last: (i32, i32),
    origin_norm: [f32; 2],
    last_norm: [f32; 2],
    dragged: bool,
}

impl Held {
    fn press(&mut self, at: (i32, i32), norm: [f32; 2]) {
        *self = Held {
            down: true,
            origin: at,
            last: at,
            origin_norm: norm,
            last_norm: norm,
            dragged: false,
        };
    }

    /// The pixels moved and the step's start, `None` short of a drag.
    fn moved(&mut self, at: (i32, i32), norm: [f32; 2]) -> Option<((i32, i32), [f32; 2])> {
        if !self.down {
            return None;
        }
        let from = if self.dragged {
            (self.last, self.last_norm)
        } else {
            let (dx, dy) = (at.0 - self.origin.0, at.1 - self.origin.1);
            if dx * dx + dy * dy < DRAG_THRESHOLD_SQ {
                return None;
            }
            self.dragged = true;
            (self.origin, self.origin_norm)
        };
        self.last = at;
        self.last_norm = norm;
        Some(((at.0 - from.0.0, at.1 - from.0.1), from.1))
    }
}

#[derive(Debug, Default)]
struct Ui {
    mode: UiMode,
    last_xy: Option<(i32, i32)>,
    lmb: Held,
    first_click: Option<(Instant, (i32, i32))>,
    mmb: Held,
    rmb: bool,
    xb1: bool,
    xb2: bool,
    pulses: Vec<(u32, Instant)>,
    wheel_steps: i32,
    wheel_rest: i32,
    /// The wheel's press: up or down, and since when; then a gap until.
    wheel_now: Option<(bool, Instant)>,
    wheel_free_at: Option<Instant>,
}

static UI: Mutex<Ui> = Mutex::new(Ui {
    mode: UiMode::None,
    last_xy: None,
    first_click: None,
    lmb: Held {
        down: false,
        origin: (0, 0),
        last: (0, 0),
        origin_norm: [0.5; 2],
        last_norm: [0.5; 2],
        dragged: false,
    },
    mmb: Held {
        down: false,
        origin: (0, 0),
        last: (0, 0),
        origin_norm: [0.5; 2],
        last_norm: [0.5; 2],
        dragged: false,
    },
    rmb: false,
    xb1: false,
    xb2: false,
    pulses: Vec::new(),
    wheel_steps: 0,
    wheel_rest: 0,
    wheel_now: None,
    wheel_free_at: None,
});

impl Ui {
    fn note_move_xy(&mut self, x: i32, y: i32) -> bool {
        match self.last_xy {
            None => {
                self.last_xy = Some((x, y));
                false
            }
            Some((lx, ly)) => {
                let (dx, dy) = (x - lx, y - ly);
                if dx * dx + dy * dy >= MAP_CURSOR_ACTIVATE_SQ {
                    self.last_xy = Some((x, y));
                    true
                } else {
                    false
                }
            }
        }
    }

    // Pair two completed clicks, not two presses: a second press can start a pan.
    fn map_click(&mut self, at: (i32, i32), now: Instant, limit: Duration) {
        if let Some((first, xy)) = self.first_click.take()
            && now.saturating_duration_since(first) <= limit
            && at.0.abs_diff(xy.0) <= 6
            && at.1.abs_diff(xy.1) <= 6
        {
            self.pulse(A);
        } else {
            self.first_click = Some((now, at));
        }
    }

    fn pulse(&mut self, button: u32) {
        self.pulses.retain(|(b, _)| *b != button);
        self.pulses.push((button, Instant::now()));
    }

    /// Follows the mode: a new mode starts clean (a button held across
    /// the change is never a click in it).
    fn sync(&mut self, mode: UiMode) {
        if self.mode != mode {
            *self = Ui {
                mode,
                ..Default::default()
            };
            clear_map_inputs();
            if mode != UiMode::Map {
                set_map_cursor_active(false);
            }
        }
    }
}

fn client(hwnd: *mut std::ffi::c_void) -> Option<(i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: a plain query on a window of this process.
    (unsafe { wm::GetClientRect(hwnd, &mut rect) } != 0 && rect.right > 0 && rect.bottom > 0)
        .then_some((rect.right, rect.bottom))
}

fn norm_at(x: i32, y: i32, size: (i32, i32)) -> [f32; 2] {
    [
        (x as f32 / size.0 as f32).clamp(0.0, 1.0),
        (y as f32 / size.1 as f32).clamp(0.0, 1.0),
    ]
}

/// A window message while the mouse is the menus' (`mode` not `None`):
/// the cursor's position, clicks, drags and the wheel. Returns whether it
/// was taken (the bindings do not see it).
pub(crate) fn window_message(
    mode: UiMode,
    hwnd: *mut std::ffi::c_void,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> bool {
    let mut ui = lock(&UI);
    ui.sync(mode);
    if mode == UiMode::None {
        return false;
    }
    let at = (
        (lparam & 0xffff) as u16 as i16 as i32,
        ((lparam >> 16) & 0xffff) as u16 as i16 as i32,
    );
    let size = client(hwnd);
    let norm = size.map_or_else(cursor_norm, |s| norm_at(at.0, at.1, s));
    let place = |norm: [f32; 2]| {
        let moved = cursor_norm() != norm;
        CURSOR_X.store(norm[0].to_bits(), Ordering::Relaxed);
        CURSOR_Y.store(norm[1].to_bits(), Ordering::Relaxed);
        if moved {
            HOVER_SEQ.fetch_add(1, Ordering::AcqRel);
        }
    };
    let map = mode == UiMode::Map;
    if map
        && matches!(
            message,
            wm::WM_MOUSEWHEEL | wm::WM_MBUTTONDOWN | wm::WM_RBUTTONDOWN | wm::WM_XBUTTONDOWN
        )
    {
        ui.first_click = None;
    }
    match message {
        wm::WM_MOUSEMOVE => {
            if map {
                // Recover from a release outside the window, in message order.
                if ui.lmb.down && wparam & 1 == 0 {
                    // MK_LBUTTON
                    ui.lmb = Held::default();
                    ui.first_click = None;
                }
                let already_active = map_cursor_active();
                let moved_enough = ui.note_move_xy(at.0, at.1);
                if !already_active && !moved_enough && !ui.lmb.down && !ui.mmb.down {
                    return false;
                }
                if size.is_some() {
                    place(norm);
                }
                set_map_cursor_active(true);
                let step = ui.lmb.moved(at, norm).or_else(|| ui.mmb.moved(at, norm));
                if let Some(((dx, dy), prev)) = step {
                    ui.first_click = None;
                    let mut drag = lock(&DRAG);
                    match drag.as_mut() {
                        Some(s) => {
                            s.cur_norm = norm;
                            s.dx_px = s.dx_px.saturating_add(dx);
                            s.dy_px = s.dy_px.saturating_add(dy);
                        }
                        None => {
                            *drag = Some(DragStep {
                                prev_norm: prev,
                                cur_norm: norm,
                                dx_px: dx,
                                dy_px: dy,
                            })
                        }
                    }
                }
            } else if size.is_some() {
                place(norm);
            }
        }
        wm::WM_LBUTTONDOWN | wm::WM_LBUTTONDBLCLK => {
            place(norm);
            // Consume the message, but never queue A or latch a held purchase.
            // Ui::sync also drops a pending click when entering/leaving the shop.
            if mode == UiMode::Shop {
                return true;
            }
            ui.lmb.press(at, norm);
            if map {
                ui.last_xy = Some(at);
                set_map_cursor_active(true);
            } else {
                ui.pulse(A);
            }
        }
        wm::WM_LBUTTONUP => {
            let was = std::mem::take(&mut ui.lmb);
            if map && was.down {
                let dx = i64::from(at.0 - was.origin.0);
                let dy = i64::from(at.1 - was.origin.1);
                if was.dragged || dx * dx + dy * dy >= i64::from(DRAG_THRESHOLD_SQ) {
                    ui.first_click = None;
                } else {
                    // SAFETY: reads the user's double-click interval without changing it.
                    let ms = unsafe {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime()
                    };
                    ui.map_click(at, Instant::now(), Duration::from_millis(ms.into()));
                }
            }
        }
        wm::WM_MBUTTONDOWN if map => {
            place(norm);
            ui.last_xy = Some(at);
            set_map_cursor_active(true);
            ui.mmb.press(at, norm);
        }
        wm::WM_MBUTTONUP if map => {
            let was = std::mem::take(&mut ui.mmb);
            if was.down && !was.dragged {
                ui.pulse(X);
            }
        }
        wm::WM_MBUTTONDOWN | wm::WM_MBUTTONUP => {}
        wm::WM_RBUTTONDOWN => {
            if map {
                set_map_cursor_active(true);
            }
            ui.rmb = true;
            ui.pulse(B);
        }
        wm::WM_RBUTTONUP => ui.rmb = false,
        wm::WM_XBUTTONDOWN | wm::WM_XBUTTONUP => {
            let down = message == wm::WM_XBUTTONDOWN;
            let (held, button) = if (wparam >> 16) & 0xffff == 2 {
                (&mut ui.xb2, RIGHT_SHOULDER)
            } else {
                (&mut ui.xb1, LEFT_SHOULDER)
            };
            *held = down;
            if down {
                ui.pulse(button);
            }
        }
        wm::WM_MOUSEWHEEL => {
            let delta = i32::from((wparam >> 16) as u16 as i16);
            if map && crate::mousehook::map_zoom_hooked() {
                set_map_cursor_active(true);
                ZOOM_WHEEL.fetch_add(delta, Ordering::Relaxed);
            } else {
                ui.wheel_rest += delta;
                let notches = ui.wheel_rest / 120;
                ui.wheel_rest %= 120;
                ui.wheel_steps = (ui.wheel_steps + notches).clamp(-16, 16);
            }
        }
        _ => return false,
    }
    true
}

/// The pad the mouse makes on the menus now; `buttons` the mouse buttons
/// held now (bits by virtual key, as `GetAsyncKeyState` has them), so a
/// release the window missed lets go.
pub(super) fn pad(mode: UiMode, buttons_held: u32) -> PadState {
    let mut ui = lock(&UI);
    ui.sync(mode);
    if mode == UiMode::None {
        return PadState::default();
    }
    let held = |vk: u32| buttons_held & (1 << vk) != 0;
    // On the map, polling can see button-up before the queued WM_LBUTTONUP.
    // Leave the click intact until its release message or an unpressed move.
    if mode != UiMode::Map && !held(1) {
        ui.lmb = Held::default();
    }
    if !held(2) {
        ui.rmb = false;
    }
    if !held(4) {
        ui.mmb = Held::default();
    }
    if !held(5) {
        ui.xb1 = false;
    }
    if !held(6) {
        ui.xb2 = false;
    }
    let now = Instant::now();
    ui.pulses.retain(|(_, at)| now.duration_since(*at) < PULSE);
    let mut buttons = ui.pulses.iter().fold(0, |v, (b, _)| v | b);
    if mode == UiMode::Menu && ui.lmb.down {
        buttons |= A;
    }
    if ui.rmb {
        buttons |= B;
    }
    if ui.xb1 {
        buttons |= LEFT_SHOULDER;
    }
    if ui.xb2 {
        buttons |= RIGHT_SHOULDER;
    }
    // The wheel: one press per notch, a gap between.
    if let Some((_, since)) = ui.wheel_now
        && now.duration_since(since) >= WHEEL_PULSE
    {
        ui.wheel_now = None;
        ui.wheel_free_at = Some(now + WHEEL_GAP);
    }
    if ui.wheel_now.is_none() && ui.wheel_steps != 0 && ui.wheel_free_at.is_none_or(|t| now >= t) {
        let up = ui.wheel_steps > 0;
        ui.wheel_steps -= if up { 1 } else { -1 };
        ui.wheel_now = Some((up, now));
    }
    let mut pad = PadState {
        buttons,
        ..Default::default()
    };
    if let Some((up, _)) = ui.wheel_now {
        match mode {
            UiMode::Menu | UiMode::Shop => pad.buttons |= if up { UP } else { DOWN },
            // The map without the zoom hook: the triggers zoom.
            _ => {
                if up {
                    pad.right_trigger = 1.0;
                } else {
                    pad.left_trigger = 1.0;
                }
            }
        }
    }
    pad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_consumes_clicks_but_keeps_navigation_and_keyboard_confirm() {
        let _guard = lock(&TEST_INPUT);
        use UiMode::{Menu, Shop};
        let send = |mode, msg, wp| window_message(mode, std::ptr::null_mut(), msg, wp, 0);
        pad(UiMode::None, 0);
        assert_eq!(menu_mode(Some("modal")), Menu);
        assert!(send(Menu, wm::WM_LBUTTONDOWN, 1));
        assert_eq!(pad(Menu, 2).buttons, A);
        assert_eq!(menu_mode(Some("hud_shop_menu")), Shop);
        assert_eq!(pad(Shop, 2), PadState::default());
        for msg in [wm::WM_LBUTTONDOWN, wm::WM_LBUTTONDBLCLK] {
            assert!(send(Shop, msg, 1));
            assert_eq!(pad(Shop, 2), PadState::default());
            assert_eq!(menu_mode(Some("modal")), Shop);
            assert!(send(Shop, wm::WM_LBUTTONUP, 0));
            assert_eq!(pad(Shop, 0), PadState::default());
        }
        let keyboard = PadState { buttons: A, ..Default::default() };
        assert_eq!(super::super::with_keys(pad(Shop, 0), &keyboard), keyboard);
        assert!(send(Shop, wm::WM_MOUSEWHEEL, 120 << 16));
        assert_eq!(pad(Shop, 0).buttons, UP);
        assert!(send(Shop, wm::WM_RBUTTONDOWN, 2));
        assert_eq!(pad(Shop, 4).buttons & (A | B), B);
        assert!(send(Shop, wm::WM_LBUTTONDOWN, 1));
        assert_eq!(pad(Menu, 2), PadState::default());
        assert_eq!(menu_mode(Some("modal")), Menu);
        assert!(send(Menu, wm::WM_LBUTTONDOWN, 1));
        assert_eq!(pad(Menu, 2).buttons, A);
        pad(UiMode::None, 0);
    }

    #[test]
    fn stationary_mouse_does_not_steal_map_cursor_and_pad_yields_it_back() {
        let _guard = lock(&TEST_INPUT);
        let mut ui = Ui::default();
        assert!(!ui.note_move_xy(500, 300));
        assert!(!ui.note_move_xy(500, 300));
        assert!(!ui.note_move_xy(501, 300));
        assert!(ui.note_move_xy(503, 300));

        set_map_cursor_active(true);
        ZOOM_WHEEL.store(120, Ordering::Relaxed);
        on_pad_activity();
        assert!(!map_cursor_active());
        assert_eq!(ZOOM_WHEEL.load(Ordering::Relaxed), 0);
    }

    static TEST_INPUT: Mutex<()> = Mutex::new(());
    #[test]
    fn drag_and_single_click_do_not_place_waypoint_but_double_click_does() {
        let _guard = lock(&TEST_INPUT);
        let hwnd = std::ptr::null_mut();
        let mode = UiMode::Map;
        pad(UiMode::None, 0);
        window_message(mode, hwnd, wm::WM_LBUTTONDOWN, 0, 0);
        window_message(mode, hwnd, wm::WM_MOUSEMOVE, 1, (20 << 16) | 40);
        window_message(mode, hwnd, wm::WM_LBUTTONUP, 0, (20 << 16) | 40);
        let drag = take_drag().unwrap();
        assert_eq!((drag.dx_px, drag.dy_px), (40, 20));
        assert_eq!(pad(mode, 0).buttons & A, 0);
        window_message(mode, hwnd, wm::WM_LBUTTONDOWN, 0, 0);
        window_message(mode, hwnd, wm::WM_LBUTTONUP, 0, 0);
        assert_eq!(pad(mode, 0).buttons & A, 0);
        window_message(mode, hwnd, wm::WM_LBUTTONDOWN, 0, 0);
        assert_eq!(pad(mode, 0).buttons & A, 0);
        window_message(mode, hwnd, wm::WM_LBUTTONUP, 0, 0);
        assert_eq!(pad(mode, 0).buttons & A, A);
        assert!(lock(&UI).first_click.is_none());
        assert_eq!(pad(UiMode::None, 0).buttons, 0);
    }

    #[test]
    fn map_clicks_must_be_nearby_and_in_time() {
        let mut ui = Ui::default();
        let now = Instant::now();
        let limit = Duration::from_millis(400);
        ui.map_click((50, 50), now, limit);
        ui.map_click((80, 50), now, limit);
        assert!(ui.pulses.is_empty());
        let later = now + limit + Duration::from_millis(1);
        ui.map_click((80, 50), later, limit);
        assert!(ui.pulses.is_empty());
        ui.map_click((82, 49), later + limit, limit);
        assert_eq!(ui.pulses.len(), 1);
        assert!(ui.first_click.is_none());
    }

    #[test]
    fn map_click_pair_is_cancelled_by_drag_zoom_or_switching_ui() {
        let _guard = lock(&TEST_INPUT);
        let msg = |m, w, xy| window_message(UiMode::Map, std::ptr::null_mut(), m, w, xy);
        let click = || {
            msg(wm::WM_LBUTTONDOWN, 1, 0);
            msg(wm::WM_LBUTTONUP, 0, 0);
        };
        for change in 0..5 {
            pad(UiMode::None, 0);
            click();
            match change {
                0 => {
                    msg(wm::WM_MOUSEWHEEL, 120 << 16, 0);
                }
                1 => {
                    pad(UiMode::Menu, 0);
                }
                2 => {
                    msg(wm::WM_LBUTTONDOWN, 1, 0);
                    msg(wm::WM_MOUSEMOVE, 1, 30);
                    msg(wm::WM_LBUTTONUP, 0, 0);
                }
                3 => {
                    msg(wm::WM_RBUTTONDOWN, 2, 0);
                }
                _ => {
                    msg(wm::WM_LBUTTONDOWN, 1, 0);
                    msg(wm::WM_LBUTTONUP, 0, 20);
                }
            }
            click();
            assert_eq!(pad(UiMode::Map, 0).buttons & A, 0);
        }
        msg(wm::WM_LBUTTONDBLCLK, 1, 0);
        msg(wm::WM_LBUTTONUP, 0, 0);
        assert_eq!(pad(UiMode::Map, 0).buttons & A, A);
        pad(UiMode::None, 0);
        window_message(UiMode::Menu, std::ptr::null_mut(), wm::WM_LBUTTONDOWN, 1, 0);
        assert_eq!(pad(UiMode::Menu, 0).buttons & A, A);
        pad(UiMode::None, 0);
    }

    #[test]
    fn wheel_does_not_leak_from_map_or_menu() {
        let _guard = lock(&TEST_INPUT);
        let hwnd = std::ptr::null_mut();
        pad(UiMode::None, 0);
        window_message(UiMode::Map, hwnd, wm::WM_MOUSEWHEEL, 120 << 16, 0);
        assert_eq!(pad(UiMode::Map, 0).right_trigger, 1.);
        window_message(UiMode::Menu, hwnd, wm::WM_MOUSEWHEEL, 120 << 16, 0);
        let p = pad(UiMode::Menu, 0);
        assert_eq!((p.buttons, p.right_trigger), (UP, 0.));
        assert_eq!(pad(UiMode::None, 0).buttons, 0);
    }
}
