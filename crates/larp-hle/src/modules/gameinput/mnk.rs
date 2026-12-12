//! Mouse and keyboard as one gamepad (`LARP_MNK=1`; off unless set).
//!
//! Ported from Darner (GPL-3.0, TrustNo1, git.gtahub.st/trustno1/Darner,
//! release v2026.12.04.01: `crates/darner-hle/src/modules/gameinput.rs` and
//! `mnk.rs`, `crates/darner-core/src/pad.rs`), so a player gets the same keys
//! and the same mouse as there:
//!
//! - the mouse turns the title's camera 1:1 (`crate::mousehook`): Windows raw
//!   input, no pointer speed or acceleration, `LARP_MOUSE_SENS` radians per
//!   count (default 0.0015) times the title's own zoom scale, `[` and `]` a
//!   step of 15% down and up while playing (logged, not saved),
//!   `LARP_MOUSE_INVERT_Y=1` turns up and down around;
//! - the mouse is captured (hidden, kept in the window) while the world is
//!   played, and let go on pause menus, the map, the F10 menu, the title's
//!   own menus, when the window loses focus, and with F6 (F6 again, or a
//!   click in the window, takes it back);
//! - the mouse buttons by seat: on foot, as a passenger and flying, left =
//!   RT (fire), right = LT (aim); driving, left = RB, right = LB; middle = R3
//!   everywhere;
//! - the keys: Darner's stand-in table (WASD move, I/J/K/L look, Z/C
//!   triggers, Space, R, Shift and Ctrl, the letters by where they are on
//!   the keyboard) plus `bindings.ini` (`LARP_MNK_BINDINGS`, Darner's file
//!   format; unset: `bindings.ini` in the package's folder or `bin\`, else
//!   Darner's own default): a key the file binds drives
//!   only what the file says. `LARP_BINDINGS_ONLY=1`: the file's keys alone.
//!   In the driver's seat W and S are throttle and brake (RT, LT);
//! - the weapon wheel: while it is open the mouse pushes the right stick
//!   toward where it moves (`LARP_WHEEL_SENS`, default 0.008).
//!
//! The map accepts left or middle drag, wheel zoom and a left double-click
//! for a waypoint. Menus accept hover, a single click and wheel navigation.
//! In normal binding mode, Q/E switch pages, Tab exits the pause screen,
//! and W/S navigate the map sidebar and shops. Hold an unbound G before W/S
//! for in-world lists.
//! The keyboard also works alongside a connected controller.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Instant;

use larp_core::pad::{PadControl, letter_in_layout};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};
use crate::mousehook::{self, VehicleSeat};

const DEFAULT_MOUSE_SENS: f32 = 0.0015;
const MIN_MOUSE_SENS: f32 = 0.00005;
const MAX_MOUSE_SENS: f32 = 0.05;
const DEFAULT_WHEEL_SENS: f32 = 0.008;
const WHEEL_DEADZONE: f32 = 0.28;
/// The key that lets the mouse go and takes it back (F7 to F10 are the layer's own).
pub(crate) const VK_TOGGLE: u32 = 0x75; // F6
pub(crate) const VK_SENS_DOWN: u32 = 0xDB; // [
pub(crate) const VK_SENS_UP: u32 = 0xDD; // ]

fn var_is(name: &str, value: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == value)
}

fn var_f32(name: &str) -> Option<f32> {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
}

/// Mouse and keyboard is on: `LARP_MNK=1` at the start, then the F10 menu's switch
/// ([`set_enabled`]).
static ON: LazyLock<std::sync::atomic::AtomicBool> =
    LazyLock::new(|| std::sync::atomic::AtomicBool::new(var_is("LARP_MNK", "1")));
/// The mouse may turn the camera while mouse and keyboard is on (`LARP_NATIVE_MOUSE=0` never).
static NATIVE_MOUSE_ALLOWED: LazyLock<bool> = LazyLock::new(|| !var_is("LARP_NATIVE_MOUSE", "0"));
static MOUSE_INVERT_Y: LazyLock<bool> = LazyLock::new(|| var_is("LARP_MOUSE_INVERT_Y", "1"));
static BINDINGS_ONLY: LazyLock<bool> = LazyLock::new(|| var_is("LARP_BINDINGS_ONLY", "1"));
static MOUSE_SENS_BITS: LazyLock<AtomicU32> = LazyLock::new(|| {
    let sens = var_f32("LARP_MOUSE_SENS")
        .unwrap_or(DEFAULT_MOUSE_SENS)
        .clamp(MIN_MOUSE_SENS, MAX_MOUSE_SENS);
    AtomicU32::new(sens.to_bits())
});
static WHEEL_SENS: LazyLock<f32> = LazyLock::new(|| {
    var_f32("LARP_WHEEL_SENS")
        .unwrap_or(DEFAULT_WHEEL_SENS)
        .clamp(0.0005, 0.1)
});

/// Mouse and keyboard is on (`LARP_MNK=1`, or the F10 menu's switch).
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The F10 menu's switch: mouse and keyboard on or off while the title runs. Off lets the
/// mouse go at once; the camera hook and the raw mouse input stay in place and only act
/// while it is on.
pub fn set_enabled(on: bool) {
    if ON.swap(on, Ordering::SeqCst) == on {
        return;
    }
    if !on {
        on_focus_lost();
    }
    tracing::info!(on, "mouse and keyboard: switched in the menu");
}

/// The mouse turns the camera (on with mouse and keyboard; `LARP_NATIVE_MOUSE=0` off).
pub fn native_mouse_enabled() -> bool {
    enabled() && *NATIVE_MOUSE_ALLOWED
}

/// Whether the camera hook and the raw mouse input are put in place at the start, so the
/// menu's switch can turn mouse and keyboard on later (`LARP_NATIVE_MOUSE=0`: not).
pub(crate) fn native_mouse_allowed() -> bool {
    *NATIVE_MOUSE_ALLOWED
}

pub fn mouse_sensitivity() -> f32 {
    f32::from_bits(MOUSE_SENS_BITS.load(Ordering::Relaxed))
}

pub fn mouse_invert_y() -> bool {
    *MOUSE_INVERT_Y
}

/// Sensitivity times `factor` (`[`, `]`), within its bounds; logged.
pub fn adjust_mouse_sensitivity(factor: f32) -> f32 {
    let next = (mouse_sensitivity() * factor).clamp(MIN_MOUSE_SENS, MAX_MOUSE_SENS);
    MOUSE_SENS_BITS.store(next.to_bits(), Ordering::Relaxed);
    tracing::info!(
        sensitivity = format_args!("{next:.5}"),
        "mouse and keyboard: mouse sensitivity (LARP_MOUSE_SENS) now"
    );
    next
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn now_us() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_micros() as u64
}

// ---------------------------------------------------------------------------
// Keys: Darner's stand-in table and `bindings.ini`.
// ---------------------------------------------------------------------------

const VK_ESCAPE: u8 = 0x1B;
const VK_TAB: u8 = 0x09;
const VK_RETURN: u8 = 0x0D;
const VK_BACK: u8 = 0x08;
const VK_UP: u8 = 0x26;
const VK_DOWN: u8 = 0x28;
const VK_LEFT: u8 = 0x25;
const VK_RIGHT: u8 = 0x27;

/// The stand-in pad's keys (Darner's table): key, button. The letters are
/// read by where they are on the keyboard ([`pad_key`]).
const FALLBACK_BUTTONS: [(u8, u32); 20] = [
    (VK_ESCAPE, MENU),
    (VK_TAB, VIEW),
    (VK_RETURN, A),
    (VK_BACK, B),
    (b'X', X),
    (b'Y', Y),
    (VK_UP, UP),
    (VK_DOWN, DOWN),
    (VK_LEFT, LEFT),
    (VK_RIGHT, RIGHT),
    (b'Q', LEFT_SHOULDER),
    (b'E', RIGHT_SHOULDER),
    (b'F', LEFT_STICK),
    (b'H', RIGHT_STICK),
    (0x20, A),           // Space
    (b'R', B),           // reload / back
    (0xA0, LEFT_STICK),  // LShift
    (0xA1, LEFT_STICK),  // RShift
    (0xA2, RIGHT_STICK), // LCtrl
    (0xA3, RIGHT_STICK), // RCtrl
];
const KEY_LT: u8 = b'Z';
const KEY_RT: u8 = b'C';
const KEY_MOVE_UP: u8 = b'W';
const KEY_MOVE_DOWN: u8 = b'S';
const KEY_MOVE_LEFT: u8 = b'A';
const KEY_MOVE_RIGHT: u8 = b'D';
const KEY_LOOK_UP: u8 = b'I';
const KEY_LOOK_DOWN: u8 = b'K';
const KEY_LOOK_LEFT: u8 = b'J';
const KEY_LOOK_RIGHT: u8 = b'L';

/// Where the table's letters are (scan code, set 1) and the letter a US
/// layout prints there: the same keys under the fingers on every layout.
const LETTER_POSITIONS: [(u32, u8); 17] = [
    (0x10, b'Q'),
    (0x11, b'W'),
    (0x12, b'E'),
    (0x13, b'R'),
    (0x15, b'Y'),
    (0x17, b'I'),
    (0x1E, b'A'),
    (0x1F, b'S'),
    (0x20, b'D'),
    (0x21, b'F'),
    (0x23, b'H'),
    (0x24, b'J'),
    (0x25, b'K'),
    (0x26, b'L'),
    (0x2C, b'Z'),
    (0x2D, b'X'),
    (0x2E, b'C'),
];

/// Which of the table's keys `key` is: a letter by its place, other keys by
/// their virtual key; 0 for a letter in none of the table's places.
fn pad_key(key: &KeyState) -> u8 {
    match LETTER_POSITIONS
        .iter()
        .find(|(scan, _)| *scan == key.scan_code)
    {
        Some(&(_, letter)) => letter,
        None if key.virtual_key.is_ascii_uppercase() => 0,
        None => key.virtual_key,
    }
}

/// Whether a held key is the one a binding names: the same key, or the left
/// or right one of a binding to plain Shift, Ctrl or Alt.
fn same_key(bound: u8, held: u8) -> bool {
    bound == held
        || matches!(
            (bound, held),
            (0x10, 0xA0 | 0xA1) | (0x11, 0xA2 | 0xA3) | (0x12, 0xA4 | 0xA5)
        )
}

/// Whether `key` is the key a `bindings.ini` binding `bound` names. A key at one of the
/// table's letter places is read by its place only ([`pad_key`]): on AZERTY the key printed Q
/// sits at the US A place and is A, not also the Q a binding like `RB = Q` names (issue 741:
/// moving left took cover too). Other keys (M, V, G, ...) by the layout's virtual key, and
/// Shift, Ctrl and Alt either side ([`same_key`]).
fn binding_held(bound: u8, key: &KeyState) -> bool {
    if LETTER_POSITIONS.iter().any(|(scan, _)| *scan == key.scan_code) {
        pad_key(key) == bound
    } else {
        same_key(bound, key.virtual_key)
    }
}

const BUTTON_NAMES: &[(&str, u32)] = &[
    ("A", A),
    ("B", B),
    ("X", X),
    ("Y", Y),
    ("LB", LEFT_SHOULDER),
    ("RB", RIGHT_SHOULDER),
    ("LS", LEFT_STICK),
    ("RS", RIGHT_STICK),
    ("Menu", MENU),
    ("View", VIEW),
    ("DpadUp", UP),
    ("DpadDown", DOWN),
    ("DpadLeft", LEFT),
    ("DpadRight", RIGHT),
];
/// The triggers, the left stick's four ways, the right stick's.
const AXES: [&str; 10] = [
    "LT",
    "RT",
    "MoveLeft",
    "MoveRight",
    "MoveDown",
    "MoveUp",
    "LookLeft",
    "LookRight",
    "LookDown",
    "LookUp",
];

/// Darner's own `bindings.ini`, for when `LARP_MNK_BINDINGS` names none.
const DEFAULT_BINDINGS: &str = "\
Sensitivity = 0.135
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
RT = Mouse1
LT = Mouse2
A = Shift, Enter
B = R, Backspace
X = Space
Y = F
LB = Tab
RB = Q
LS = Ctrl
RS = Mouse3
Menu = Esc
View = V
DpadUp = Up
DpadDown = Down
DpadLeft = Left
DpadRight = Right
";

struct Bindings {
    buttons: Vec<(u8, u32)>,
    axes: [Vec<u8>; 10],
}

fn key(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0]);
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        // The mouse buttons are the seat's (see the module); the wheel is not
        // read. Both are accepted so Darner's file loads as it is.
        "MOUSE1" => 1,
        "MOUSE2" => 2,
        "MOUSE3" => 4,
        "MOUSE4" => 5,
        "MOUSE5" => 6,
        "WHEELUP" => 0x0E,
        "WHEELDOWN" => 0x0F,
        "BACKSPACE" => 8,
        "TAB" => 9,
        "ENTER" => 13,
        "SHIFT" => 16,
        "CTRL" => 17,
        "ALT" => 18,
        "ESC" => 27,
        "SPACE" => 32,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        _ => return None,
    })
}

fn parse(file: &str) -> Result<Bindings, String> {
    let mut b = Bindings {
        buttons: Vec::new(),
        axes: Default::default(),
    };
    // A byte-order mark (Notepad, PowerShell 5's `Set-Content -Encoding utf8`) is no binding.
    let file = file.strip_prefix('\u{feff}').unwrap_or(file);
    for (i, line) in file.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let err = || format!("line {}: {}", i + 1, line);
        let (out, input) = line.split_once('=').ok_or_else(err)?;
        let out = out.trim();
        // The old stick mode's setting; the native mouse has its own.
        if out.eq_ignore_ascii_case("Sensitivity") {
            continue;
        }
        let keys = input
            .split(',')
            .map(|k| key(k).ok_or_else(err))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some((_, bit)) = BUTTON_NAMES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(out))
        {
            b.buttons.extend(keys.into_iter().map(|k| (k, *bit)));
        } else {
            let index = AXES
                .iter()
                .position(|s| s.eq_ignore_ascii_case(out))
                .ok_or_else(err)?;
            b.axes[index].extend(keys);
        }
    }
    Ok(b)
}

static BINDINGS: LazyLock<Bindings> = LazyLock::new(|| {
    let (from, text) = match std::env::var_os("LARP_MNK_BINDINGS") {
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => (path.to_string_lossy().into_owned(), text),
            Err(e) => {
                tracing::warn!(path = %path.to_string_lossy(), error = %e, "mouse and keyboard: bindings file not read, Darner's defaults used");
                ("the defaults".to_owned(), DEFAULT_BINDINGS.to_owned())
            }
        },
        // Unset: `bindings.ini` in the package's folder (beside `series-x.cmd`), then in
        // `bin\`, if there is one; else Darner's defaults.
        None => std::env::current_exe()
            .ok()
            .and_then(|exe| {
                let bin = exe.parent()?.to_path_buf();
                let root = bin.parent().map(std::path::Path::to_path_buf);
                root.into_iter().chain(Some(bin)).map(|dir| dir.join("bindings.ini")).find(|f| f.is_file())
            })
            .and_then(|file| std::fs::read_to_string(&file).ok().map(|text| (file.display().to_string(), text)))
            .unwrap_or_else(|| ("the defaults".to_owned(), DEFAULT_BINDINGS.to_owned())),
    };
    match parse(&text) {
        Ok(b) => {
            tracing::info!(
                from,
                buttons = b.buttons.len(),
                bindings_only = *BINDINGS_ONLY,
                "mouse and keyboard: key bindings"
            );
            b
        }
        Err(e) => {
            tracing::warn!(
                from,
                error = e,
                "mouse and keyboard: a binding is wrong, Darner's defaults used"
            );
            parse(DEFAULT_BINDINGS).unwrap_or(Bindings {
                buttons: Vec::new(),
                axes: Default::default(),
            })
        }
    }
});

/// The keys bound to each gamepad control, first choice first, for the keyboard
/// prompts (`larp_game::prompts::use_bound_keys`); `None` while mouse and keyboard
/// is off. The right stick is the mouse, so a look way without a key has none.
/// Ported from Darner (`mnk::prompt_keys`).
pub fn prompt_keys() -> Option<Vec<(PadControl, Vec<u8>)>> {
    enabled().then(|| bound_controls(&BINDINGS))
}

/// [`prompt_keys`] for one set of bindings.
fn bound_controls(b: &Bindings) -> Vec<(PadControl, Vec<u8>)> {
    const BUTTON_CONTROLS: [(u32, PadControl); 14] = [
        (A, PadControl::A),
        (B, PadControl::B),
        (X, PadControl::X),
        (Y, PadControl::Y),
        (LEFT_SHOULDER, PadControl::LeftShoulder),
        (RIGHT_SHOULDER, PadControl::RightShoulder),
        (LEFT_STICK, PadControl::LeftStick),
        (RIGHT_STICK, PadControl::RightStick),
        (MENU, PadControl::Menu),
        (VIEW, PadControl::View),
        (UP, PadControl::Up),
        (DOWN, PadControl::Down),
        (LEFT, PadControl::Left),
        (RIGHT, PadControl::Right),
    ];
    // In `AXES`' order.
    const AXIS_CONTROLS: [PadControl; 10] = [
        PadControl::LeftTrigger,
        PadControl::RightTrigger,
        PadControl::LeftStickLeft,
        PadControl::LeftStickRight,
        PadControl::LeftStickDown,
        PadControl::LeftStickUp,
        PadControl::RightStickLeft,
        PadControl::RightStickRight,
        PadControl::RightStickDown,
        PadControl::RightStickUp,
    ];
    let buttons = BUTTON_CONTROLS.iter().map(|&(bit, control)| {
        let keys = b
            .buttons
            .iter()
            .filter(|&&(_, on)| on == bit)
            .map(|&(key, _)| key);
        (control, keys.collect())
    });
    let axes = AXIS_CONTROLS
        .iter()
        .zip(&b.axes)
        .enumerate()
        .filter(|(i, (_, keys))| *i < 6 || !keys.is_empty())
        .map(|(_, (&control, keys))| (control, keys.clone()));
    buttons.chain(axes).collect()
}

/// For the keyboard prompts: the letter the player's layout prints where the US
/// layout has each of A to Z (Z for W on AZERTY). From Darner.
pub fn printed_letters() -> [u8; 26] {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MAPVK_VSC_TO_VK, MapVirtualKeyExW,
    };
    // SAFETY: plain queries of the calling thread's layout; no pointers.
    let layout = unsafe { GetKeyboardLayout(0) };
    std::array::from_fn(|i| {
        letter_in_layout(b'A' + i as u8, |scan| unsafe {
            MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK, layout)
        })
    })
}

/// The pad from `bindings.ini` alone (`LARP_BINDINGS_ONLY=1`). Driving, MoveUp
/// and MoveDown also press the right and left triggers.
fn bound_only_pad(keys: &[KeyState], b: &Bindings, driving: bool) -> PadState {
    let held = |vk: u8| {
        keys.iter()
            .any(|k| binding_held(vk, k))
    };
    let axis = |i: usize| -> f32 {
        if b.axes[i].iter().any(|&vk| held(vk)) {
            1.0
        } else {
            0.0
        }
    };
    let buttons = b
        .buttons
        .iter()
        .fold(0, |all, &(vk, bit)| if held(vk) { all | bit } else { all });
    let (lt, rt, left_x, up, down) = (axis(0), axis(1), axis(3) - axis(2), axis(5), axis(4));
    let (left_trigger, right_trigger, left_y) = if driving {
        (lt.max(down), rt.max(up), 0.0)
    } else {
        (lt, rt, up - down)
    };
    PadState {
        buttons,
        left_trigger,
        right_trigger,
        left_x,
        left_y,
        right_x: axis(7) - axis(6),
        right_y: axis(9) - axis(8),
    }
}

/// The keys' pad: the table, and the file's buttons, a key the file binds
/// driving only that. Driving: W and S are the triggers, Shift and Ctrl
/// pitch (the table's stick clicks on them are off).
fn stand_in_pad(keys: &[KeyState], seat: VehicleSeat) -> PadState {
    let b = &*BINDINGS;
    let driving = seat == VehicleSeat::Driver;
    if *BINDINGS_ONLY {
        return bound_only_pad(keys, b, driving);
    }
    let on_key = |vk: u8| -> f32 {
        if keys.iter().any(|k| pad_key(k) == vk) {
            1.0
        } else {
            0.0
        }
    };
    let rebound = |vk: u8| b.buttons.iter().any(|&(key, _)| same_key(key, vk));
    let on = |vk: u8| if rebound(vk) { 0.0 } else { on_key(vk) };
    let buttons = FALLBACK_BUTTONS
        .iter()
        .filter(|&&(vk, _)| {
            !(driving && matches!(vk, 0xA0..=0xA3)) && !rebound(vk) && on_key(vk) != 0.0
        })
        .fold(0, |all, (_, bit)| all | bit);
    let buttons = b.buttons.iter().fold(buttons, |all, &(vk, bit)| {
        if keys
            .iter()
            .any(|k| binding_held(vk, k))
        {
            all | bit
        } else {
            all
        }
    });
    let (left_trigger, right_trigger, left_y) = if driving {
        (
            on(KEY_LT).max(on(KEY_MOVE_DOWN)),
            on(KEY_RT).max(on(KEY_MOVE_UP)),
            on_key(0xA0) - on_key(0xA2),
        )
    } else {
        (on(KEY_LT), on(KEY_RT), on(KEY_MOVE_UP) - on(KEY_MOVE_DOWN))
    };
    PadState {
        buttons,
        left_trigger,
        right_trigger,
        left_x: on(KEY_MOVE_RIGHT) - on(KEY_MOVE_LEFT),
        left_y,
        right_x: on(KEY_LOOK_RIGHT) - on(KEY_LOOK_LEFT),
        right_y: on(KEY_LOOK_UP) - on(KEY_LOOK_DOWN),
    }
}

// ---------------------------------------------------------------------------
// The mouse.
// ---------------------------------------------------------------------------

static GAME_HWND: AtomicUsize = AtomicUsize::new(0);
static RAW_DX: AtomicI32 = AtomicI32::new(0);
static RAW_DY: AtomicI32 = AtomicI32::new(0);
static CAPTURED: AtomicBool = AtomicBool::new(false);
/// The player has not let the mouse go with F6.
static USER_WANTS: AtomicBool = AtomicBool::new(true);
/// The mouse buttons the window's messages have seen down (bit = virtual key 1, 2, 4).
static LATCHED: AtomicU32 = AtomicU32::new(0);
/// Buttons held when the mouse was taken: not given to the title until let go.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);
/// The block and time of the last delta handed out, and the delta: both of
/// the title's look cameras may ask within one frame.
static BLEND_LATCH: Mutex<(usize, u64, i32, i32)> = Mutex::new((0, 0, 0, 0));
// Mouse port from VGLALALA/vodka-rdna v1.2.1 (Darner), GPL-3.0. Adapted for larp-amd 4.6.1.
static WHEEL: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
static STICK_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub(crate) fn stick_routed() -> bool {
    STICK_MODE.load(Ordering::Acquire) != 0
}
fn positional(pos: (f32, f32), delta: (i32, i32), scale: f32) -> (f32, f32) {
    let x = pos.0 + delta.0 as f32 * scale;
    let y = pos.1 - delta.1 as f32 * scale;
    let divisor = x.hypot(y).max(1.0);
    (x / divisor, y / divisor)
}
fn manual_stick(keys: &[KeyState]) -> bool {
    let key = |vk| keys.iter().any(|k| binding_held(vk, k));
    key(0x12) && !key(VK_RETURN) && !key(VK_TAB)
}

pub fn mouse_captured() -> bool {
    CAPTURED.load(Ordering::Relaxed)
}

/// The mouse's motion since the last call, for the look hook; repeated for
/// the second camera that asks within 1.5 ms.
pub fn take_mouse_delta_for_block(block: usize) -> (i32, i32) {
    if !mouse_captured() {
        RAW_DX.store(0, Ordering::Relaxed);
        RAW_DY.store(0, Ordering::Relaxed);
        return (0, 0);
    }
    let now = now_us();
    let mut latch = lock(&BLEND_LATCH);
    let (last_block, last_us, last_dx, last_dy) = *latch;
    if block != 0 && last_block != 0 && block != last_block && now.saturating_sub(last_us) < 1_500 {
        return (last_dx, last_dy);
    }
    let dx = RAW_DX.swap(0, Ordering::AcqRel);
    let dy = RAW_DY.swap(0, Ordering::AcqRel);
    *latch = (block, now, dx, dy);
    (dx, dy)
}

/// Asks for raw mouse input on the title's window (its own thread).
pub(crate) fn register_raw_mouse(hwnd: HWND) {
    use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RegisterRawInputDevices};
    if !native_mouse_allowed() || hwnd.is_null() {
        return;
    }
    // SAFETY: a plain query.
    if !unsafe { wm::GetParent(hwnd) }.is_null() {
        return;
    }
    GAME_HWND.store(hwnd as usize, Ordering::Relaxed);
    let rid = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: 0,
        hwndTarget: hwnd,
    };
    // SAFETY: one valid entry for `hwnd`.
    if unsafe { RegisterRawInputDevices(&rid, 1, size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
        tracing::warn!(error = %std::io::Error::last_os_error(), "mouse and keyboard: RegisterRawInputDevices failed");
    } else {
        tracing::info!("mouse and keyboard: raw mouse input on the title's window");
    }
}

/// `WM_INPUT`: the mouse's motion, while captured.
pub(crate) fn on_raw_input(lparam: isize) {
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTHEADER, RID_INPUT,
        RIM_TYPEMOUSE,
    };
    let mut buf = [0u64; 8];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: a buffer large enough for a mouse's `RAWINPUT` (48 bytes).
    let read = unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            buf.as_mut_ptr().cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if read == u32::MAX || (read as usize) < size_of::<RAWINPUTHEADER>() {
        return;
    }
    // SAFETY: 8-byte aligned, holds at least the header.
    let raw = unsafe { &*(buf.as_ptr() as *const RAWINPUT) };
    if raw.header.dwType != RIM_TYPEMOUSE {
        return;
    }
    // SAFETY: a mouse's data.
    let mouse = unsafe { &raw.data.mouse };
    // Absolute pointers (tablets, remote desktop) give positions, not motion: left out.
    if (mouse.usFlags & MOUSE_MOVE_ABSOLUTE) == 0 {
        RAW_DX.fetch_add(mouse.lLastX, Ordering::Relaxed);
        RAW_DY.fetch_add(mouse.lLastY, Ordering::Relaxed);
    }
}

/// Keeps the cursor inside the window's client area (1 px in).
pub(crate) fn refresh_cursor_clip(hwnd: HWND) {
    if !mouse_captured() || hwnd.is_null() {
        return;
    }
    let mut rect = RECT::default();
    // SAFETY: plain queries on a live window.
    unsafe {
        if wm::GetClientRect(hwnd, &mut rect) == 0 {
            return;
        }
        let mut tl = POINT {
            x: rect.left,
            y: rect.top,
        };
        let mut br = POINT {
            x: rect.right,
            y: rect.bottom,
        };
        if ClientToScreen(hwnd, &mut tl) == 0 || ClientToScreen(hwnd, &mut br) == 0 {
            return;
        }
        if br.x - tl.x > 4 && br.y - tl.y > 4 {
            tl.x += 1;
            tl.y += 1;
            br.x -= 1;
            br.y -= 1;
        }
        wm::ClipCursor(&RECT {
            left: tl.x,
            top: tl.y,
            right: br.x,
            bottom: br.y,
        });
    }
}

/// Asks the window's thread to set its cursor again (hidden while captured).
fn notify_window_cursor(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    // SAFETY: a posted message to a window of ours.
    unsafe {
        wm::PostMessageW(
            hwnd,
            wm::WM_SETCURSOR,
            hwnd as usize,
            (wm::HTCLIENT as isize) | ((wm::WM_MOUSEMOVE as isize) << 16),
        );
    }
}

/// Takes the mouse or lets it go.
fn apply_capture(capture: bool) {
    let capture = capture && native_mouse_enabled();
    if CAPTURED.swap(capture, Ordering::SeqCst) == capture {
        return;
    }
    RAW_DX.store(0, Ordering::Relaxed);
    RAW_DY.store(0, Ordering::Relaxed);
    let hwnd = GAME_HWND.load(Ordering::Relaxed) as HWND;
    mousehook::reset_camera_lock();
    if capture {
        // Buttons already down (the click that took it) stay the player's own.
        SWALLOWED.store(LATCHED.load(Ordering::Relaxed), Ordering::Relaxed);
        refresh_cursor_clip(hwnd);
        tracing::info!("mouse and keyboard: mouse captured");
    } else {
        SWALLOWED.store(0, Ordering::Relaxed);
        // SAFETY: lets the cursor go.
        unsafe { wm::ClipCursor(std::ptr::null()) };
        tracing::info!(
            cause = mousehook::menu_or_paused_cause(),
            "mouse and keyboard: mouse let go"
        );
    }
    notify_window_cursor(hwnd);
}

fn focused() -> bool {
    let hwnd = GAME_HWND.load(Ordering::Relaxed);
    // SAFETY: a plain query.
    hwnd != 0 && unsafe { wm::GetForegroundWindow() } as usize == hwnd
}

/// The window's mouse button messages (the title's thread). Returns true
/// for a click the title is not to see: the one that takes the mouse back.
pub(crate) fn on_button(message: u32) -> bool {
    let (bit, down) = match message {
        wm::WM_LBUTTONDOWN => (1 << 1, true),
        wm::WM_LBUTTONUP => (1 << 1, false),
        wm::WM_RBUTTONDOWN => (1 << 2, true),
        wm::WM_RBUTTONUP => (1 << 2, false),
        wm::WM_MBUTTONDOWN => (1 << 4, true),
        wm::WM_MBUTTONUP => (1 << 4, false),
        _ => return false,
    };
    if down {
        LATCHED.fetch_or(bit, Ordering::Relaxed);
    } else {
        LATCHED.fetch_and(!bit, Ordering::Relaxed);
        SWALLOWED.fetch_and(!bit, Ordering::Relaxed);
    }
    // A left click in the window while the player let the mouse go takes it back.
    if message == wm::WM_LBUTTONDOWN && !mouse_captured() && !USER_WANTS.load(Ordering::Relaxed) {
        USER_WANTS.store(true, Ordering::Relaxed);
        return true;
    }
    false
}

/// The window lost the focus: no button-up messages are coming.
pub(crate) fn on_focus_lost() {
    LATCHED.store(0, Ordering::Relaxed);
    apply_capture(false);
}

/// F6: let the mouse go, or take it back.
pub(crate) fn toggle_capture() {
    let wants = !USER_WANTS.load(Ordering::Relaxed);
    USER_WANTS.store(wants, Ordering::Relaxed);
    tracing::info!(wants, "mouse and keyboard: F6");
}

/// The mouse buttons as the pad, by seat, and the weapon wheel's stick.
fn mouse_pad(seat: VehicleSeat, manual: bool, keyboard_look: bool) -> PadState {
    let mut pad = PadState::default();
    let wheel = mouse_captured() && mousehook::is_radial_wheel_active();
    let mode = if !mouse_captured() {
        0
    } else if wheel {
        1
    } else if manual {
        2
    } else if mousehook::camera_locked_for_minigame() {
        3
    } else {
        0
    };
    let previous = STICK_MODE.swap(mode, Ordering::AcqRel);
    if previous != mode {
        *lock(&WHEEL) = (0., 0.);
        *lock(&BLEND_LATCH) = (0, 0, 0, 0);
        RAW_DX.store(0, Ordering::Relaxed);
        RAW_DY.store(0, Ordering::Relaxed);
    }
    if mode != 0 {
        let mut pos = lock(&WHEEL);
        let delta = (
            RAW_DX.swap(0, Ordering::AcqRel),
            RAW_DY.swap(0, Ordering::AcqRel),
        );
        if keyboard_look && !wheel {
            *pos = (0., 0.);
        } else {
            let scale = if wheel { *WHEEL_SENS } else { 0.045 * 0.06 };
            *pos = positional(*pos, delta, scale);
            let len = pos.0.hypot(pos.1);
            if !wheel {
                (pad.right_x, pad.right_y) = *pos;
            } else if len >= WHEEL_DEADZONE {
                (pad.right_x, pad.right_y) = (pos.0 / len, pos.1 / len);
            }
        }
    }
    if !mouse_captured() {
        return pad;
    }
    let held = LATCHED.load(Ordering::Relaxed) & !SWALLOWED.load(Ordering::Relaxed);
    let (lmb, rmb, mmb) = (held & 1 << 1 != 0, held & 1 << 2 != 0, held & 1 << 4 != 0);
    if mmb {
        pad.buttons |= RIGHT_STICK;
    }
    if seat == VehicleSeat::Driver {
        if !wheel {
            if rmb {
                pad.buttons |= LEFT_SHOULDER;
            }
            if lmb {
                pad.buttons |= RIGHT_SHOULDER;
            }
        }
    } else {
        pad.left_trigger = if rmb { 1.0 } else { 0.0 };
        pad.right_trigger = if lmb { 1.0 } else { 0.0 };
    }
    pad
}

// The same physical key must never press both a shoulder and a d-pad direction.
// Interpret only keyboard events here, before merging real controller and mouse input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Navigation {
    #[default]
    Gameplay,
    InWorldList,
    Shop,
    Tabs,
    Map,
    VehicleWheel,
}

impl Navigation {
    fn select(ui: super::menumouse::UiMode, cause: Option<&str>, vehicle_wheel: bool) -> Self {
        use super::menumouse::UiMode;
        match ui {
            UiMode::Map => Self::Map,
            UiMode::Shop => Self::Shop,
            UiMode::Menu => match cause {
                Some("hud_shop_menu" | "modal") => Self::Shop,
                Some("no_local_player") => Self::Gameplay,
                // The map handler is inactive during tab changes. sys_pause and
                // extra_pause still describe a menu. Even a second read of the
                // cause returning None must not reverse Q while UI mode is Menu.
                _ => Self::Tabs,
            },
            UiMode::None if vehicle_wheel => Self::VehicleWheel,
            UiMode::None => Self::Gameplay,
        }
    }
    // In-world prompts (such as pump choices) can keep the camera captured
    // and never raise the ordinary shop flag. G is a momentary modifier
    // only while unbound. Never infer a menu from a jump or enter-vehicle key.
    fn with_list_key(self, keys: &[KeyState], bindings: &Bindings) -> Self {
        if self == Self::Gameplay
            && keys.iter().any(|k| binding_held(b'G', k))
            && !bindings.buttons.iter().any(|&(vk, _)| vk == b'G')
            && !bindings.axes.iter().any(|axis| axis.contains(&b'G'))
        {
            Self::InWorldList
        } else {
            self
        }
    }
    fn button(self, vk: u8) -> u32 {
        match vk {
            // Close the pause map like Esc. A is the same action as a waypoint click.
            VK_TAB if matches!(self, Self::Map | Self::Tabs) => MENU,
            VK_RETURN if self == Self::Map => A,
            b'W' if matches!(self, Self::Map | Self::Shop | Self::InWorldList) => UP,
            b'S' if matches!(self, Self::Map | Self::Shop | Self::InWorldList) => DOWN,
            _ if self == Self::InWorldList => 0,
            b'Q' if self != Self::Gameplay => LEFT_SHOULDER,
            b'E' if self != Self::Gameplay => RIGHT_SHOULDER,
            // Keep the map D-pad free for its sidebar. Q/E already switch tabs.
            VK_LEFT if self == Self::VehicleWheel => LEFT_SHOULDER,
            VK_RIGHT if self == Self::VehicleWheel => RIGHT_SHOULDER,
            _ => 0,
        }
    }
}

const NAV_KEYS: [u8; 8] = [b'W', b'S', b'Q', b'E', VK_LEFT, VK_RIGHT, VK_TAB, VK_RETURN];
const WAIT_FOR_RELEASE: u32 = u32::MAX;
#[derive(Default)]
struct NavigationKeys {
    held: [Option<u32>; NAV_KEYS.len()],
}
static NAVIGATION_KEYS: Mutex<NavigationKeys> = Mutex::new(NavigationKeys {
    held: [None; NAV_KEYS.len()],
});

impl NavigationKeys {
    fn read(&mut self, keys: &[KeyState], seat: VehicleSeat, nav: Navigation) -> PadState {
        if self.held == [None; NAV_KEYS.len()] && keys.is_empty() {
            return stand_in_pad(keys, seat);
        }
        let menu_alt = matches!(nav, Navigation::Map | Navigation::Tabs | Navigation::Shop)
            && keys.iter().any(|k| binding_held(0x12, k));
        let mut next = [None; NAV_KEYS.len()];
        let mut extra = 0;
        let mut filtered = Vec::new();
        let mut skip = false;
        for (index, k) in keys.iter().enumerate() {
            // Match binding_held: a physical letter wins. With no matching
            // scan code use the virtual key, so Q cannot leak into RB.
            let vk = match pad_key(k) {
                0 => k.virtual_key,
                physical => physical,
            };
            if let Some(i) = NAV_KEYS.iter().position(|v| *v == vk) {
                // Keep system shortcuts out of menus, including purchase confirmation.
                let requested = if menu_alt && matches!(vk, VK_TAB | VK_RETURN) {
                    WAIT_FOR_RELEASE
                } else {
                    nav.button(vk)
                };
                let role = match self.held[i] {
                    // A movement key pressed before G stays movement until released.
                    Some(0) if nav == Navigation::InWorldList && matches!(vk, b'W' | b'S') => 0,
                    // A direction held to bring up the radio must stay down for the wheel's lifetime.
                    Some(0)
                        if nav == Navigation::VehicleWheel && matches!(vk, VK_LEFT | VK_RIGHT) =>
                    {
                        0
                    }
                    // Do not auto-scroll when entering a shop while moving, or drive away
                    // when leaving a menu with W held. Wait for a fresh press.
                    Some(old) if old != requested => WAIT_FOR_RELEASE,
                    _ => requested,
                };
                next[i] = Some(role);
                if role != 0 {
                    if !skip {
                        filtered.extend_from_slice(&keys[..index]);
                        skip = true;
                    }
                    if role != WAIT_FOR_RELEASE {
                        extra |= role;
                    }
                    continue;
                }
            }
            if skip {
                filtered.push(*k);
            }
        }
        self.held = next;
        let mut k = stand_in_pad(if skip { &filtered } else { keys }, seat);
        k.buttons |= extra;
        k
    }
}

/// One poll's stand-in pad from the keys and the mouse; also takes the mouse
/// or lets it go for what is on the screen.
pub(super) fn pad(keys: &[KeyState]) -> PadState {
    use super::menumouse::{self, UiMode};
    let foreground = focused();
    let ui = if foreground {
        mousehook::ui_mode()
    } else {
        UiMode::None
    };
    let cause = mousehook::menu_or_paused_cause();
    let in_menu = ui != UiMode::None || cause.is_some() || crate::settings::is_open();
    let mut physical = 0u32;
    if ui != UiMode::None {
        for vk in [1, 2, 4, 5, 6] {
            // SAFETY: Win32 read-only key state for the foreground window.
            if unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk) } < 0
            {
                physical |= 1 << vk;
            }
        }
    }
    let ui_pad = menumouse::pad(ui, physical);
    apply_capture(USER_WANTS.load(Ordering::Relaxed) && foreground && !in_menu);
    let seat = mousehook::vehicle_seat();
    let manual = !*BINDINGS_ONLY && manual_stick(keys);
    // Only the actual interaction (or deliberate Alt override) changes W/S into left-stick Y.
    // A temporarily stationary camera by itself must never cut the throttle.
    let wheel = mouse_captured() && mousehook::is_radial_wheel_active();
    let interaction =
        mouse_captured() && (manual || mousehook::minigame_controls_active()) && !wheel;
    let nav = Navigation::select(
        ui,
        cause,
        wheel
            && matches!(
                seat,
                VehicleSeat::Driver | VehicleSeat::Passenger | VehicleSeat::AircraftPilot
            ),
    );
    let nav = if foreground && !in_menu && !wheel && !manual {
        nav.with_list_key(keys, &BINDINGS)
    } else {
        nav
    };
    let key_seat = if interaction { VehicleSeat::None } else { seat };
    let k = if *BINDINGS_ONLY {
        stand_in_pad(keys, key_seat)
    } else {
        lock(&NAVIGATION_KEYS).read(keys, key_seat, nav)
    };
    let m = mouse_pad(seat, manual, k.right_x != 0.0 || k.right_y != 0.0);
    if ui != UiMode::None {
        return super::with_keys(ui_pad, &k);
    }
    let further = |a: f32, b: f32| if b.abs() > a.abs() { b } else { a };
    PadState {
        buttons: k.buttons | m.buttons,
        left_trigger: further(k.left_trigger, m.left_trigger),
        right_trigger: further(k.right_trigger, m.right_trigger),
        left_x: k.left_x,
        left_y: k.left_y,
        right_x: further(k.right_x, m.right_x),
        right_y: further(k.right_y, m.right_y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_with_a_byte_order_mark_are_read() {
        let with = format!("\u{feff}{DEFAULT_BINDINGS}");
        let a = parse(&with).expect("read with a byte-order mark");
        let b = parse(DEFAULT_BINDINGS).expect("the defaults");
        assert_eq!(a.buttons.len(), b.buttons.len());
    }

    fn held(vks: &[u8]) -> Vec<KeyState> {
        vks.iter()
            .map(|&vk| KeyState {
                virtual_key: vk,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn mouse_stick_holds_angle_and_clamps_radius() {
        let p = positional((0., 0.), (300, -400), 0.01);
        assert!((p.0 - 0.6).abs() < 1e-5 && (p.1 - 0.8).abs() < 1e-5);
        assert_eq!(positional(p, (0, 0), 0.01), p);
        assert_eq!(positional((0., 0.), (-1, 1), 0.25), (-0.25, -0.25));
    }
    #[test]
    fn alt_override_avoids_windows_shortcuts() {
        assert!(manual_stick(&held(&[0xA4])));
        assert!(manual_stick(&held(&[0xA5])));
        for vk in [VK_TAB, VK_RETURN] {
            assert!(!manual_stick(&held(&[0xA4, vk])));
        }
        assert!(!manual_stick(&held(&[0xA2, 0xA0])));
    }
    #[test]
    fn darners_default_file_parses() {
        let b = parse(DEFAULT_BINDINGS).unwrap();
        assert!(b.buttons.contains(&(0x20, X)));
        assert_eq!(b.axes[5], vec![b'W']);
    }

    #[test]
    fn a_bound_key_drives_only_its_binding() {
        // Space is A in the table and X in the file: X alone.
        let pad = stand_in_pad(&held(&[0x20]), VehicleSeat::None);
        assert_eq!(pad.buttons, X);
    }

    #[test]
    fn azerty_keys_match_bindings_by_place_only() {
        let key = |scan_code, vk: u8| KeyState {
            scan_code,
            virtual_key: vk,
            ..Default::default()
        };
        // AZERTY: printed Q at the US A place, printed A at the US Q place.
        assert!(binding_held(b'A', &key(0x1E, b'Q')));
        assert!(!binding_held(b'Q', &key(0x1E, b'Q')));
        assert!(binding_held(b'Q', &key(0x10, b'A')));
        // A letter outside the places goes by what the layout prints; Shift either side.
        assert!(binding_held(b'M', &key(0x27, b'M')));
        assert!(binding_held(0x10, &key(0x2A, 0xA0)));
    }

    #[test]
    fn driving_w_is_the_throttle() {
        let w = [KeyState {
            scan_code: 0x11,
            virtual_key: b'W',
            ..Default::default()
        }];
        let on_foot = stand_in_pad(&w, VehicleSeat::None);
        assert_eq!((on_foot.left_y, on_foot.right_trigger), (1.0, 0.0));
        let driving = stand_in_pad(&w, VehicleSeat::Driver);
        assert_eq!((driving.left_y, driving.right_trigger), (0.0, 1.0));
    }

    #[test]
    fn world_list_modifier_respects_existing_bindings_and_input_order() {
        use Navigation::*;
        let g = held(&[b'G']);
        let unbound = parse("MoveUp = W\nMoveDown = S\n").unwrap();
        for bound in ["A = G\n", "MoveUp = G\n"] {
            assert_eq!(Gameplay.with_list_key(&g, &parse(bound).unwrap()), Gameplay);
        }
        for other in [Tabs, Map, VehicleWheel, Shop] {
            assert_eq!(other.with_list_key(&g, &unbound), other);
        }
        assert_eq!(Gameplay.with_list_key(&g, &unbound), InWorldList);
        for (key, dir) in [(b'W', UP), (b'S', DOWN)] {
            let mut nav = NavigationKeys::default();
            let mut press = |mode, keys: &[u8]| nav.read(&held(keys), VehicleSeat::Driver, mode);
            let movement = press(Gameplay, &[key]);
            assert_eq!(press(InWorldList, &[key]), movement);
            press(InWorldList, &[]);
            assert_eq!(
                press(InWorldList, &[key]),
                PadState {
                    buttons: dir,
                    ..Default::default()
                }
            );
            assert_eq!(press(Gameplay, &[key]), PadState::default());
            press(Gameplay, &[]);
            assert_eq!(press(Gameplay, &[key]), movement);
        }
    }

    #[test]
    fn navigation_contexts() {
        use super::super::menumouse::UiMode;
        use Navigation::*;
        assert_eq!(
            Navigation::select(UiMode::Menu, Some("hud_shop_menu"), false),
            Shop
        );
        assert_eq!(Navigation::select(UiMode::Menu, Some("modal"), false), Shop);
        assert_eq!(
            Navigation::select(UiMode::Menu, Some("hud_pause_menu"), false),
            Tabs
        );
        assert_eq!(
            Navigation::select(UiMode::Map, Some("frontend"), false),
            Map
        );
        for cause in [
            Some("sys_pause"),
            Some("extra_pause"),
            Some("frontend"),
            Some("menu_pause"),
            Some("user_pause"),
            None,
        ] {
            assert_eq!(Navigation::select(UiMode::Menu, cause, false), Tabs);
        }
        assert_eq!(
            Navigation::select(UiMode::Menu, Some("no_local_player"), false),
            Gameplay
        );
        assert_eq!(Navigation::select(UiMode::None, None, true), VehicleWheel);
        assert_eq!(
            Navigation::select(UiMode::None, Some("hud_shop_menu"), false),
            Gameplay
        );
    }

    #[test]
    fn contextual_nav_only_one_action() {
        use Navigation::*;
        let key = |vk| KeyState {
            virtual_key: vk,
            scan_code: LETTER_POSITIONS
                .iter()
                .find(|(_, v)| *v == vk)
                .map_or(0, |p| p.0),
            ..Default::default()
        };
        let press = |vk, mode| NavigationKeys::default().read(&[key(vk)], VehicleSeat::None, mode);
        for (vk, button) in [(b'W', UP), (b'S', DOWN), (VK_UP, UP), (VK_DOWN, DOWN)] {
            let p = press(vk, Shop);
            assert_eq!(
                (p.buttons, p.left_y, p.left_trigger, p.right_trigger),
                (button, 0., 0., 0.)
            );
        }
        for mode in [Map, VehicleWheel, Tabs, Shop] {
            for (vk, button) in [(b'Q', LEFT_SHOULDER), (b'E', RIGHT_SHOULDER)] {
                assert_eq!(press(vk, mode).buttons, button);
            }
            for (vk, button, direction) in [
                (VK_LEFT, LEFT_SHOULDER, LEFT),
                (VK_RIGHT, RIGHT_SHOULDER, RIGHT),
            ] {
                assert_eq!(
                    press(vk, mode).buttons,
                    if mode == VehicleWheel {
                        button
                    } else {
                        direction
                    }
                );
            }
        }
        for vk in NAV_KEYS {
            assert_eq!(
                press(vk, Gameplay),
                stand_in_pad(&[key(vk)], VehicleSeat::None)
            );
        }
        let mut keys = NavigationKeys::default();
        let driver = VehicleSeat::Driver;
        let w = [key(b'W')];
        assert_eq!(keys.read(&w, driver, VehicleWheel).right_trigger, 1.);
        assert_eq!(keys.read(&w, driver, Shop), PadState::default());
        keys.read(&[], driver, Shop);
        assert_eq!(keys.read(&w, driver, Shop).buttons, UP);
        assert_eq!(keys.read(&w, driver, Gameplay), PadState::default());
        keys.read(&[], driver, Gameplay);
        assert_eq!(keys.read(&w, driver, Gameplay).right_trigger, 1.);
        let left = key(VK_LEFT);
        assert_eq!(keys.read(&[left], driver, Gameplay).buttons, LEFT);
        assert_eq!(
            keys.read(&[left, key(b'E')], driver, VehicleWheel).buttons,
            LEFT | RIGHT_SHOULDER
        );
        keys.read(&[], driver, VehicleWheel);
        assert_eq!(
            keys.read(&[left], driver, VehicleWheel).buttons,
            LEFT_SHOULDER
        );
        assert_eq!(keys.read(&[left], driver, Gameplay).buttons, 0);
        let p = keys.read(&[key(b'W'), key(b'E'), key(b'A')], driver, VehicleWheel);
        assert_eq!(
            (p.right_trigger, p.buttons, p.left_x),
            (1., RIGHT_SHOULDER, -1.)
        );
    }

    #[test]
    fn map_sidebar_uses_directions_without_movement_or_throttle() {
        use Navigation::*;
        for seat in [VehicleSeat::None, VehicleSeat::Driver] {
            for (vk, arrow, button) in [(b'W', VK_UP, UP), (b'S', VK_DOWN, DOWN)] {
                let mut nav = NavigationKeys::default();
                // Gameplay movement uses physical scan codes, including on non-US layouts.
                let movement = [KeyState {
                    virtual_key: vk,
                    scan_code: if vk == b'W' { 0x11 } else { 0x1f },
                    ..Default::default()
                }];
                let expected = stand_in_pad(&held(&[arrow]), seat);
                let mut direction = PadState::default();
                direction.buttons = button;
                assert_eq!(expected, direction);
                assert_eq!(nav.read(&movement, seat, Map), expected);
                let both = [movement[0], held(&[arrow])[0]];
                assert_eq!(nav.read(&both, seat, Map), expected);
                // Holding a selection through map exit must not move the player.
                assert_eq!(nav.read(&movement, seat, Gameplay), PadState::default());
                nav.read(&[], seat, Gameplay);
                let normal = stand_in_pad(&movement, seat);
                assert_ne!(normal, PadState::default());
                assert_eq!(nav.read(&movement, seat, Gameplay), normal);
                assert_eq!(nav.read(&movement, seat, Map), PadState::default());
                nav.read(&[], seat, Map);
                assert_eq!(nav.read(&movement, seat, Map), expected);
            }
        }
        for (arrow, direction) in [(VK_LEFT, LEFT), (VK_RIGHT, RIGHT)] {
            let mut nav = NavigationKeys::default();
            for mode in [Tabs, Map, Tabs, Map] {
                let p = nav.read(&held(&[arrow]), VehicleSeat::None, mode);
                assert_eq!(p.buttons, direction);
            }
        }
    }

    #[test]
    fn shop_enter_confirms_but_alt_enter_does_not_buy() {
        let mut keys = NavigationKeys::default();
        let mut read = |vks: &[u8]| keys.read(&held(vks), VehicleSeat::None, Navigation::Shop);
        assert_eq!(read(&[0xA4, VK_RETURN]).buttons, 0);
        assert_eq!(read(&[VK_RETURN]).buttons, 0);
        read(&[]);
        assert_eq!(read(&[VK_RETURN]).buttons, A);
    }

    #[test]
    fn pause_and_map_keep_the_same_shoulders_and_exit() {
        use Navigation::*;
        for (key, button) in [
            (b'Q', LEFT_SHOULDER),
            (b'E', RIGHT_SHOULDER),
            (VK_TAB, MENU),
        ] {
            let mut keys = NavigationKeys::default();
            let mut read =
                |mode, vks: &[u8]| keys.read(&held(vks), VehicleSeat::None, mode).buttons;
            for mode in [Tabs, Map, Tabs, Map, Tabs] {
                assert_eq!(read(mode, &[key]), button);
            }
            assert_eq!(read(Gameplay, &[key]), 0);
            read(Gameplay, &[]);
            assert_eq!(read(Tabs, &[key]), button);
        }
        let mut keys = NavigationKeys::default();
        for (mode, vks) in [(Tabs, &[0xA4, VK_TAB][..]), (Map, &[VK_TAB][..])] {
            assert_eq!(keys.read(&held(vks), VehicleSeat::None, mode).buttons, 0);
        }
    }

    #[test]
    fn map_exit_and_waypoint_remain_scoped() {
        use Navigation::*;
        let mut nav = NavigationKeys::default();
        let mut read = |mode, keys: &[u8]| nav.read(&held(keys), VehicleSeat::None, mode).buttons;
        for (key, action) in [(VK_TAB, MENU), (VK_RETURN, A)] {
            read(Map, &[]);
            assert_eq!(read(Map, &[key]), action);
            // Tab must keep the same role across a pause/map transition.
            assert_eq!(read(Tabs, &[key]), if key == VK_TAB { MENU } else { 0 });
            assert_eq!(read(Gameplay, &[key]), 0);
            read(Gameplay, &[]);
            assert_eq!(
                read(Gameplay, &[key]),
                stand_in_pad(&held(&[key]), VehicleSeat::None).buttons
            );
            assert_eq!(read(Map, &[key]), 0);
            read(Map, &[]);
            assert_eq!(read(Map, &[0xA4, key]), 0);
            assert_eq!(read(Map, &[key]), 0);
            read(Map, &[]);
            assert_eq!(read(Map, &[0xA5, key]), 0);
            read(Map, &[]);
            assert_eq!(read(Map, &[key]), action);
        }
    }
}
