//! The PC keyboard layout of mouse and keyboard (the default; `mnk_layout` in the
//! settings, `LARP_MNK_LAYOUT=darner` for Darner's stand-in table and `bindings.ini`,
//! `super::mnk`).
//!
//! The title reads a gamepad only, so every key still ends as a pad control. What
//! changes is that the keys are read by what is on the screen ([`Context`]): a menu,
//! on foot (also as a passenger), driving, or flying. Each [`Action`] is one key in
//! some of those contexts; in one context a key does one thing, and keys that mean
//! something only in play (Shift, Ctrl, R) do nothing on a menu.
//!
//! The keys follow GTA V's and RDR2's PC defaults where the title has the control:
//! WASD, Shift sprint, Space jump, F enter / exit / interact (the title has one
//! button for all three), R melee and reload, Q cover, Ctrl crouch, Tab the weapon
//! wheel, C look behind, M the map, Esc the pause menu, the arrows the phone and the
//! D-pad; driving Space handbrake, E horn, H headlights, Q radio; menus Enter, Esc,
//! Q and E for the tabs. What each pad control does in each context follows the
//! title's own control table (`uiSettingsGamepadControlsData`, as larp-amd pull
//! request 917 reads it).
//!
//! Every action marked rebindable can be given another key in the title's Settings
//! (`apps/larp` `display_menu`), saved in `pc_bindings.ini` beside `settings.ini`.
//!
//! A key held while the context changes keeps the meaning it had when it went down
//! ([`Latch`]): Esc opens the pause menu on foot and is back on a menu, and the Esc
//! that opened it does not also back out of it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, RwLock};

use larp_core::pad::PadControl;

use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};

/// What the keys drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Context {
    /// A pause, map, shop, front-end or modal screen, or the F10 menu.
    Menu,
    /// On foot, or as a passenger.
    OnFoot,
    /// In a car's or a bike's driver's seat.
    Driving,
    /// In an aircraft's pilot's seat.
    Flying,
}

/// A key: a letter or digit by its place on the keyboard (set 1 scan code, the US
/// key there), so the same keys are under the fingers on every layout; other keys by
/// their virtual key (Shift, Ctrl, Alt either side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Place(u32),
    Vk(u8),
}

/// What a key drives on the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    Button(u32),
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Lt,
    Rt,
}

/// The middle mouse button (as Windows names it; `super::mnk` gives it as a key).
pub(crate) const VK_MBUTTON: u8 = 0x04;
/// Left and right click, given as keys on a menu only (select and back).
pub(crate) const VK_LBUTTON: u8 = 0x01;
pub(crate) const VK_RBUTTON: u8 = 0x02;
/// The mouse wheel a notch up and down: not Windows keys (0x0E and 0x0F are
/// unassigned there); the host gives a notch as a short press of these
/// (`super::mnk::wheel_key`).
pub(crate) const VK_WHEEL_UP: u8 = 0x0E;
pub(crate) const VK_WHEEL_DOWN: u8 = 0x0F;
const VK_BACK: u8 = 0x08;
const VK_TAB: u8 = 0x09;
const VK_RETURN: u8 = 0x0D;
const VK_SHIFT: u8 = 0x10;
const VK_CONTROL: u8 = 0x11;
const VK_ESCAPE: u8 = 0x1B;
const VK_SPACE: u8 = 0x20;
const VK_PRIOR: u8 = 0x21; // Page Up
const VK_NEXT: u8 = 0x22; // Page Down
const VK_LEFT: u8 = 0x25;
const VK_UP: u8 = 0x26;
const VK_RIGHT: u8 = 0x27;
const VK_DOWN: u8 = 0x28;
const VK_NUMPAD4: u8 = 0x64;
const VK_NUMPAD5: u8 = 0x65;
const VK_NUMPAD6: u8 = 0x66;
const VK_NUMPAD8: u8 = 0x68;

const Q: Key = Key::Place(0x10);
const W: Key = Key::Place(0x11);
const E: Key = Key::Place(0x12);
const R: Key = Key::Place(0x13);
const P: Key = Key::Place(0x19);
const KEY_A: Key = Key::Place(0x1E);
const S: Key = Key::Place(0x1F);
const D: Key = Key::Place(0x20);
const F: Key = Key::Place(0x21);
const G: Key = Key::Place(0x22);
const H: Key = Key::Place(0x23);
const Z: Key = Key::Place(0x2C);
const C: Key = Key::Place(0x2E);
const M: Key = Key::Place(0x32);

use Context::{Driving, Flying, Menu, OnFoot};

const ALL: &[Context] = &[Menu, OnFoot, Driving, Flying];
const PLAY: &[Context] = &[OnFoot, Driving, Flying];

/// One key's job.
pub(crate) struct Action {
    /// Its name in `pc_bindings.ini`.
    pub(crate) id: &'static str,
    /// Its name in the Settings rows.
    pub(crate) label: &'static str,
    contexts: &'static [Context],
    out: Out,
    key: Key,
    /// Offered for rebinding in the Settings (else a fixed extra key).
    pub(crate) rebind: bool,
}

const fn act(id: &'static str, label: &'static str, contexts: &'static [Context], out: Out, key: Key) -> Action {
    Action { id, label, contexts, out, key, rebind: true }
}

const fn fixed(id: &'static str, contexts: &'static [Context], out: Out, key: Key) -> Action {
    Action { id, label: "", contexts, out, key, rebind: false }
}

const fn b(bit: u32) -> Out {
    Out::Button(bit)
}

/// Every key's job, rebindable ones grouped by the context they belong to.
pub(crate) const ACTIONS: &[Action] = &[
    // On foot.
    act("forward", "Move forward", &[OnFoot], Out::MoveUp, W),
    act("back", "Move back", &[OnFoot], Out::MoveDown, S),
    act("left", "Move left", &[OnFoot], Out::MoveLeft, KEY_A),
    act("right", "Move right", &[OnFoot], Out::MoveRight, D),
    act("sprint", "Sprint", &[OnFoot], b(A), Key::Vk(VK_SHIFT)),
    act("jump", "Jump / climb", &[OnFoot], b(X), Key::Vk(VK_SPACE)),
    act("interact", "Interact / enter / exit vehicle", PLAY, b(Y), F),
    act("melee", "Melee / reload", &[OnFoot, Driving], b(B), R),
    act("cover", "Take cover", &[OnFoot], b(RIGHT_SHOULDER), Q),
    act("crouch", "Crouch", &[OnFoot], b(LEFT_STICK), Key::Vk(VK_CONTROL)),
    act("weapon_wheel", "Weapon wheel", PLAY, b(LEFT_SHOULDER), Key::Vk(VK_TAB)),
    act("look_behind", "Look behind", PLAY, b(RIGHT_STICK), C),
    // Both sticks pressed together, the title's focus (shown as L3 + R3).
    act("focus", "Focus", PLAY, b(LEFT_STICK | RIGHT_STICK), Key::Vk(VK_MBUTTON)),
    act("radar", "Expand radar", &[OnFoot], b(DOWN), Z),
    act("detonate", "Detonate", &[OnFoot], b(RIGHT), G),
    act("map", "Map", ALL, b(VIEW), M),
    act("pause", "Pause menu", PLAY, b(MENU), Key::Vk(VK_ESCAPE)),
    // Driving.
    act("accelerate", "Accelerate", &[Driving], Out::Rt, W),
    act("brake", "Brake / reverse", &[Driving], Out::Lt, S),
    act("steer_left", "Steer left", &[Driving], Out::MoveLeft, KEY_A),
    act("steer_right", "Steer right", &[Driving], Out::MoveRight, D),
    act("handbrake", "Handbrake", &[Driving], b(A), Key::Vk(VK_SPACE)),
    act("headlights", "Headlights", &[Driving], b(X), H),
    act("horn", "Horn", &[Driving], b(LEFT_STICK), E),
    act("radio", "Radio", &[Driving, Flying], b(LEFT), Q),
    act("lean_forward", "Lean forward", &[Driving], Out::MoveUp, Key::Vk(VK_SHIFT)),
    act("lean_back", "Lean back", &[Driving], Out::MoveDown, Key::Vk(VK_CONTROL)),
    // Flying.
    act("throttle_up", "Throttle up", &[Flying], Out::Rt, W),
    act("throttle_down", "Throttle down", &[Flying], Out::Lt, S),
    act("yaw_left", "Yaw left", &[Flying], b(X), KEY_A),
    act("yaw_right", "Yaw right", &[Flying], b(B), D),
    act("nose_down", "Nose down", &[Flying], Out::MoveUp, Key::Vk(VK_NUMPAD8)),
    act("nose_up", "Nose up", &[Flying], Out::MoveDown, Key::Vk(VK_NUMPAD5)),
    act("roll_left", "Roll left", &[Flying], Out::MoveLeft, Key::Vk(VK_NUMPAD4)),
    act("roll_right", "Roll right", &[Flying], Out::MoveRight, Key::Vk(VK_NUMPAD6)),
    act("aircraft_weapon", "Aircraft weapon", &[Flying], b(RIGHT_SHOULDER), Key::Vk(VK_SPACE)),
    act("landing_gear", "Landing gear", &[Flying], b(LEFT_STICK), G),
    // Menus.
    act("menu_select", "Select", &[Menu], b(A), Key::Vk(VK_RETURN)),
    act("menu_back", "Back", &[Menu], b(B), Key::Vk(VK_ESCAPE)),
    act("menu_x", "Menu option (X)", &[Menu], b(X), Key::Vk(VK_SPACE)),
    act("menu_y", "Menu option (Y)", &[Menu], b(Y), F),
    act("tab_left", "Previous tab", &[Menu], b(LEFT_SHOULDER), Q),
    act("tab_right", "Next tab", &[Menu], b(RIGHT_SHOULDER), E),
    act("map_zoom_in", "Map zoom in", &[Menu], Out::Rt, Key::Vk(VK_PRIOR)),
    act("map_zoom_out", "Map zoom out", &[Menu], Out::Lt, Key::Vk(VK_NEXT)),
    // Fixed: the phone's select and back in play (it is not seen as a menu), the
    // arrows as the D-pad, P as the pause button, the menus' stick and triggers.
    fixed("phone_select", PLAY, b(A), Key::Vk(VK_RETURN)),
    fixed("phone_back", PLAY, b(B), Key::Vk(VK_BACK)),
    fixed("menu_back_2", &[Menu], b(B), Key::Vk(VK_BACK)),
    fixed("pause_2", ALL, b(MENU), P),
    fixed("up", ALL, b(UP), Key::Vk(VK_UP)),
    fixed("down", ALL, b(DOWN), Key::Vk(VK_DOWN)),
    fixed("dpad_left", ALL, b(LEFT), Key::Vk(VK_LEFT)),
    fixed("dpad_right", ALL, b(RIGHT), Key::Vk(VK_RIGHT)),
    fixed("menu_up", &[Menu], Out::MoveUp, W),
    fixed("menu_down", &[Menu], Out::MoveDown, S),
    fixed("menu_left", &[Menu], Out::MoveLeft, KEY_A),
    fixed("menu_right", &[Menu], Out::MoveRight, D),
    // The middle button on the map: R3, its 2D / 3D switch.
    fixed("map_view", &[Menu], b(RIGHT_STICK), Key::Vk(VK_MBUTTON)),
    // The mouse on a menu: the wheel moves the selection, left click picks, right
    // click backs out (the map has its own: `crate::mapmouse`).
    fixed("menu_wheel_up", &[Menu], b(UP), Key::Vk(VK_WHEEL_UP)),
    fixed("menu_wheel_down", &[Menu], b(DOWN), Key::Vk(VK_WHEEL_DOWN)),
    fixed("menu_click", &[Menu], b(A), Key::Vk(VK_LBUTTON)),
    fixed("menu_right_click", &[Menu], b(B), Key::Vk(VK_RBUTTON)),
];

/// The keys in use: [`ACTIONS`]' own, or what `pc_bindings.ini` gives.
static KEYS: LazyLock<RwLock<Vec<Key>>> = LazyLock::new(|| RwLock::new(ACTIONS.iter().map(|a| a.key).collect()));

fn keys() -> Vec<Key> {
    KEYS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The context name a rebindable action's row is grouped under.
pub(crate) fn group_of(action: &Action) -> &'static str {
    match action.contexts.first() {
        Some(OnFoot) => "ON FOOT",
        Some(Driving) => "DRIVING",
        Some(Flying) => "FLYING",
        _ => "MENUS",
    }
}

fn is(bound: Key, key: &KeyState) -> bool {
    match bound {
        Key::Place(scan) => key.scan_code == scan,
        Key::Vk(vk) => {
            vk == key.virtual_key
                || matches!(
                    (vk, key.virtual_key),
                    (VK_SHIFT, 0xA0 | 0xA1) | (VK_CONTROL, 0xA2 | 0xA3)
                )
        }
    }
}

/// The key a pressed key is bound as: letters and digits by their place, the rest by
/// their virtual key (either Shift, either Ctrl as one).
pub(crate) fn key_of(key: &KeyState) -> Key {
    if us_char(key.scan_code).is_some() {
        return Key::Place(key.scan_code);
    }
    Key::Vk(match key.virtual_key {
        0xA0 | 0xA1 => VK_SHIFT,
        0xA2 | 0xA3 => VK_CONTROL,
        vk => vk,
    })
}

/// The US key at a letter's or digit's place.
fn us_char(scan: u32) -> Option<u8> {
    const ROWS: [(u32, &[u8]); 4] = [
        (0x02, b"1234567890"),
        (0x10, b"QWERTYUIOP"),
        (0x1E, b"ASDFGHJKL"),
        (0x2C, b"ZXCVBNM"),
    ];
    ROWS.iter().find_map(|&(first, row)| {
        scan.checked_sub(first).and_then(|i| row.get(i as usize)).copied()
    })
}

/// A key's name for the Settings rows.
pub(crate) fn key_name(key: Key) -> String {
    match key {
        Key::Place(scan) => us_char(scan).map_or_else(|| format!("key {scan:#x}"), |c| char::from(c).to_string()),
        Key::Vk(vk) => match vk {
            VK_LBUTTON => "Left mouse".into(),
            VK_RBUTTON => "Right mouse".into(),
            VK_MBUTTON => "Middle mouse".into(),
            0x05 => "Mouse 4".into(),
            0x06 => "Mouse 5".into(),
            VK_WHEEL_UP => "Wheel up".into(),
            VK_WHEEL_DOWN => "Wheel down".into(),
            VK_BACK => "Backspace".into(),
            VK_TAB => "Tab".into(),
            VK_RETURN => "Enter".into(),
            VK_SHIFT => "Shift".into(),
            VK_CONTROL => "Ctrl".into(),
            0x12 | 0xA4 | 0xA5 => "Alt".into(),
            0x14 => "Caps Lock".into(),
            VK_ESCAPE => "Esc".into(),
            VK_SPACE => "Space".into(),
            VK_PRIOR => "Page Up".into(),
            VK_NEXT => "Page Down".into(),
            0x23 => "End".into(),
            0x24 => "Home".into(),
            VK_LEFT => "Left".into(),
            VK_UP => "Up".into(),
            VK_RIGHT => "Right".into(),
            VK_DOWN => "Down".into(),
            0x2D => "Insert".into(),
            0x2E => "Delete".into(),
            0x60..=0x69 => format!("Num {}", vk - 0x60),
            0x70..=0x87 => format!("F{}", vk - 0x6F),
            0xBA => ";".into(),
            0xBB => "=".into(),
            0xBC => ",".into(),
            0xBD => "-".into(),
            0xBE => ".".into(),
            0xBF => "/".into(),
            0xC0 => "`".into(),
            0xDB => "[".into(),
            0xDC => "\\".into(),
            0xDD => "]".into(),
            0xDE => "'".into(),
            _ => format!("key {vk:#04x}"),
        },
    }
}

/// The key an action has now.
pub(crate) fn action_key(index: usize) -> Option<Key> {
    keys().get(index).copied()
}

/// Gives an action another key and saves the keys; the other rebindable action that
/// had that key in a context they share gets this one's old key (a swap), so no key
/// drives two things in one context.
pub(crate) fn rebind(index: usize, key: Key) {
    let Some(action) = ACTIONS.get(index).filter(|a| a.rebind) else { return };
    let mut all = KEYS.write().unwrap_or_else(|e| e.into_inner());
    let old = all[index];
    if old == key {
        return;
    }
    for (other, a) in ACTIONS.iter().enumerate() {
        if other != index
            && a.rebind
            && all[other] == key
            && a.contexts.iter().any(|c| action.contexts.contains(c))
        {
            all[other] = old;
        }
    }
    all[index] = key;
    let text = to_file(&all);
    drop(all);
    tracing::info!("mouse and keyboard: {} is now {}", action.id, key_name(key));
    save(&text);
}

/// Every key back to the layout's own.
pub(crate) fn reset() {
    let mut all = KEYS.write().unwrap_or_else(|e| e.into_inner());
    *all = ACTIONS.iter().map(|a| a.key).collect();
    let text = to_file(&all);
    drop(all);
    save(&text);
}

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn file() -> MutexGuard<'static, Option<PathBuf>> {
    FILE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads `pc_bindings.ini` (beside `settings`), and saves there from now on.
pub(crate) fn load(settings: &Path) {
    let path = settings.with_file_name("pc_bindings.ini");
    if let Ok(text) = std::fs::read_to_string(&path) {
        let mut all = KEYS.write().unwrap_or_else(|e| e.into_inner());
        let n = from_file(&text, &mut all);
        tracing::info!("mouse and keyboard: {n} keys from {}", path.display());
    }
    *file() = Some(path);
}

fn save(text: &str) {
    let Some(path) = file().clone() else { return };
    if let Err(e) = std::fs::write(&path, text) {
        tracing::warn!("mouse and keyboard: {} not written: {e}", path.display());
    }
}

fn key_text(key: Key) -> String {
    match key {
        Key::Place(scan) => format!("place:{scan:#04x}"),
        Key::Vk(vk) => format!("vk:{vk:#04x}"),
    }
}

fn parse_key(text: &str) -> Option<Key> {
    let (kind, n) = text.trim().split_once(':')?;
    let n = u32::from_str_radix(n.trim().trim_start_matches("0x"), 16).ok()?;
    match kind.trim() {
        "place" => Some(Key::Place(n)),
        "vk" => u8::try_from(n).ok().map(Key::Vk),
        _ => None,
    }
}

/// The keys that differ from the layout's own, one `id = key` a line.
fn to_file(all: &[Key]) -> String {
    let mut text = String::from("# PC layout keys changed in the Settings (larp-amd). Delete a line for the default.\n");
    for (a, key) in ACTIONS.iter().zip(all) {
        if a.rebind && *key != a.key {
            text.push_str(&format!("{} = {}  # {}\n", a.id, key_text(*key), key_name(*key)));
        }
    }
    text
}

/// Reads [`to_file`]'s lines into `all`; the number read.
fn from_file(text: &str, all: &mut [Key]) -> usize {
    let mut n = 0;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((id, key)) = line.split_once('=') else { continue };
        let Some(i) = ACTIONS.iter().position(|a| a.rebind && a.id == id.trim()) else { continue };
        if let Some(key) = parse_key(key) {
            all[i] = key;
            n += 1;
        }
    }
    n
}

/// The context each held key went down in: a key keeps its meaning until let go.
#[derive(Default)]
pub(crate) struct Latch {
    held: Vec<((u32, u8), Context)>,
}

impl Latch {
    /// The held keys, each with the context it went down in.
    fn update<'k>(&mut self, keys: &'k [KeyState], now: Context) -> Vec<(&'k KeyState, Context)> {
        let id = |k: &KeyState| (k.scan_code, k.virtual_key);
        self.held.retain(|(held, _)| keys.iter().any(|k| id(k) == *held));
        keys.iter()
            .map(|k| {
                let context = match self.held.iter().find(|(held, _)| *held == id(k)) {
                    Some(&(_, context)) => context,
                    None => {
                        self.held.push((id(k), now));
                        now
                    }
                };
                (k, context)
            })
            .collect()
    }
}

/// The focus key presses View (the title's single-button Focus) or L3 + R3.
static FOCUS_SINGLE: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_focus_single(on: bool) {
    FOCUS_SINGLE.store(on, Ordering::Relaxed);
}

/// What `action` presses now (the focus key follows [`FOCUS_SINGLE`]).
fn out_of(action: &Action) -> Out {
    if action.id == "focus" && FOCUS_SINGLE.load(Ordering::Relaxed) { Out::Button(VIEW) } else { action.out }
}

/// The keys' pad in `now`'s context.
pub(crate) fn pad(held: &[KeyState], now: Context, latch: &mut Latch) -> PadState {
    let bound = keys();
    let mut pad = PadState::default();
    let (mut up, mut down, mut left, mut right) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (key, context) in latch.update(held, now) {
        for (action, &bound_key) in ACTIONS.iter().zip(&bound) {
            if !action.contexts.contains(&context) || !is(bound_key, key) {
                continue;
            }
            match out_of(action) {
                Out::Button(bit) => pad.buttons |= bit,
                Out::MoveUp => up = 1.0,
                Out::MoveDown => down = 1.0,
                Out::MoveLeft => left = 1.0,
                Out::MoveRight => right = 1.0,
                Out::Lt => pad.left_trigger = 1.0,
                Out::Rt => pad.right_trigger = 1.0,
            }
        }
    }
    pad.left_x = right - left;
    pad.left_y = up - down;
    pad
}

/// A key as the prompts take it: a virtual key, a letter as its US letter.
fn prompt_byte(key: Key) -> Option<u8> {
    match key {
        Key::Place(scan) => us_char(scan),
        // The mouse has no key cap to show.
        Key::Vk(VK_LBUTTON | VK_RBUTTON | VK_MBUTTON | 0x05 | 0x06 | VK_WHEEL_UP | VK_WHEEL_DOWN) => None,
        Key::Vk(vk) => Some(vk),
    }
}

/// The pad control a prompt shows for an output.
fn control_of(out: Out) -> Option<PadControl> {
    Some(match out {
        Out::Button(A) => PadControl::A,
        Out::Button(B) => PadControl::B,
        Out::Button(X) => PadControl::X,
        Out::Button(Y) => PadControl::Y,
        Out::Button(LEFT_SHOULDER) => PadControl::LeftShoulder,
        Out::Button(RIGHT_SHOULDER) => PadControl::RightShoulder,
        Out::Button(LEFT_STICK) => PadControl::LeftStick,
        Out::Button(RIGHT_STICK) => PadControl::RightStick,
        Out::Button(MENU) => PadControl::Menu,
        Out::Button(VIEW) => PadControl::View,
        Out::Button(UP) => PadControl::Up,
        Out::Button(DOWN) => PadControl::Down,
        Out::Button(LEFT) => PadControl::Left,
        Out::Button(RIGHT) => PadControl::Right,
        Out::MoveUp => PadControl::LeftStickUp,
        Out::MoveDown => PadControl::LeftStickDown,
        Out::MoveLeft => PadControl::LeftStickLeft,
        Out::MoveRight => PadControl::LeftStickRight,
        Out::Lt => PadControl::LeftTrigger,
        Out::Rt => PadControl::RightTrigger,
        Out::Button(_) => return None,
    })
}

/// The keys each prompt names (first choice first), looked for in `order`'s contexts
/// in turn, rebindable actions before fixed ones; the triggers are the mouse buttons
/// (1 and 2) in play.
fn prompt_keys_in(order: &[Context]) -> Vec<(PadControl, Vec<u8>)> {
    let bound = keys();
    let mut out: Vec<(PadControl, Vec<u8>)> = Vec::new();
    let mut add = |control: PadControl, byte: u8| match out.iter_mut().find(|(c, _)| *c == control) {
        Some((_, list)) => {
            if !list.contains(&byte) {
                list.push(byte);
            }
        }
        None => out.push((control, vec![byte])),
    };
    if order.first() != Some(&Menu) {
        add(PadControl::LeftTrigger, 2);
        add(PadControl::RightTrigger, 1);
    }
    for &context in order {
        for rebind in [true, false] {
            for (action, &key) in ACTIONS.iter().zip(&bound) {
                if action.rebind != rebind || !action.contexts.contains(&context) {
                    continue;
                }
                if let (Some(control), Some(byte)) = (control_of(out_of(action)), prompt_byte(key)) {
                    add(control, byte);
                }
            }
        }
    }
    out
}

/// The keys the prompts name in play: on foot's first, then driving's, flying's.
pub(crate) fn prompt_keys() -> Vec<(PadControl, Vec<u8>)> {
    prompt_keys_in(&[OnFoot, Driving, Flying, Menu])
}

/// The keys the prompts name on a menu.
pub(crate) fn menu_prompt_keys() -> Vec<(PadControl, Vec<u8>)> {
    prompt_keys_in(&[Menu, OnFoot])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vk(virtual_key: u8) -> KeyState {
        KeyState { virtual_key, ..Default::default() }
    }

    fn place(scan_code: u32, virtual_key: u8) -> KeyState {
        KeyState { scan_code, virtual_key, ..Default::default() }
    }

    fn once(keys: &[KeyState], context: Context) -> PadState {
        pad(keys, context, &mut Latch::default())
    }

    fn first(keys: &[(PadControl, Vec<u8>)], control: PadControl) -> u8 {
        keys.iter().find(|(c, _)| *c == control).unwrap().1[0]
    }

    #[test]
    fn gta_keys_on_foot() {
        let button = |k: KeyState| once(&[k], OnFoot).buttons;
        assert_eq!(button(vk(0xA0)), A, "Shift sprints");
        assert_eq!(button(vk(VK_SPACE)), X, "Space jumps");
        assert_eq!(button(place(0x21, b'F')), Y, "F interacts");
        assert_eq!(button(place(0x12, b'E')), 0, "E does nothing on foot");
        assert_eq!(button(place(0x13, b'R')), B, "R melee");
        assert_eq!(button(place(0x10, b'Q')), RIGHT_SHOULDER, "Q cover");
        assert_eq!(button(vk(0xA2)), LEFT_STICK, "Ctrl crouches");
        assert_eq!(button(vk(VK_TAB)), LEFT_SHOULDER, "Tab weapon wheel");
        assert_eq!(button(place(0x32, b'M')), VIEW, "M map");
        assert_eq!(button(place(0x2F, b'V')), 0, "V does nothing");
        assert_eq!(button(vk(VK_UP)), UP, "Up the phone");
        assert_eq!(button(vk(VK_ESCAPE)), MENU, "Esc pauses");
    }

    #[test]
    fn the_mouse_on_a_menu_scrolls_picks_and_backs_out_and_middle_is_focus_in_play() {
        let button = |k: KeyState, c| once(&[k], c).buttons;
        assert_eq!(button(vk(VK_WHEEL_UP), Menu), UP);
        assert_eq!(button(vk(VK_WHEEL_DOWN), Menu), DOWN);
        assert_eq!(button(vk(VK_LBUTTON), Menu), A);
        assert_eq!(button(vk(VK_RBUTTON), Menu), B);
        assert_eq!(button(vk(VK_LBUTTON), OnFoot), 0, "left click is the mouse's own in play");
        assert_eq!(button(vk(VK_MBUTTON), OnFoot), LEFT_STICK | RIGHT_STICK, "focus as L3 + R3 (the default)");
        set_focus_single(true);
        assert_eq!(button(vk(VK_MBUTTON), OnFoot), VIEW, "focus on one key");
        set_focus_single(false);
        assert_eq!(button(vk(VK_MBUTTON), Driving), LEFT_STICK | RIGHT_STICK, "focus");
        assert_eq!(button(vk(VK_MBUTTON), Menu), RIGHT_STICK, "the map's 2D / 3D");
        assert_eq!(once(&[vk(VK_PRIOR)], Menu).right_trigger, 1.0, "map zoom in");
    }

    #[test]
    fn driving_space_handbrake_h_lights_e_horn_f_exits() {
        let button = |k: KeyState| once(&[k], Driving).buttons;
        assert_eq!(button(vk(VK_SPACE)), A);
        assert_eq!(button(place(0x23, b'H')), X);
        assert_eq!(button(place(0x12, b'E')), LEFT_STICK);
        assert_eq!(button(place(0x21, b'F')), Y);
        assert_eq!(button(place(0x10, b'Q')), LEFT);
        let w = once(&[place(0x11, b'W'), vk(0xA0)], Driving);
        assert_eq!((w.right_trigger, w.left_y, w.buttons), (1.0, 1.0, 0));
        assert_eq!(once(&[place(0x1F, b'S')], Driving).left_trigger, 1.0);
    }

    #[test]
    fn flying_w_and_s_throttle_a_and_d_yaw_the_numpad_steers() {
        let w = once(&[place(0x11, b'W')], Flying);
        assert_eq!((w.right_trigger, w.left_y), (1.0, 0.0));
        assert_eq!(once(&[place(0x1E, b'A')], Flying).buttons, X);
        assert_eq!(once(&[place(0x20, b'D')], Flying).buttons, B);
        let pitch = once(&[vk(VK_NUMPAD8), vk(VK_NUMPAD4)], Flying);
        assert_eq!((pitch.left_y, pitch.left_x), (1.0, -1.0));
        assert_eq!(once(&[place(0x22, b'G')], Flying).buttons, LEFT_STICK);
    }

    #[test]
    fn menus_enter_esc_and_q_e_for_the_tabs() {
        let button = |k: KeyState| once(&[k], Menu).buttons;
        assert_eq!(button(vk(VK_RETURN)), A);
        assert_eq!(button(vk(VK_ESCAPE)), B);
        assert_eq!(button(vk(VK_BACK)), B);
        assert_eq!(button(place(0x10, b'Q')), LEFT_SHOULDER);
        assert_eq!(button(place(0x12, b'E')), RIGHT_SHOULDER);
        assert_eq!(button(vk(VK_TAB)), 0, "Tab does not switch tabs");
        assert_eq!(button(vk(0xA0)), 0, "Shift does not confirm");
        assert_eq!(button(place(0x13, b'R')), 0, "R does not back out");
    }

    #[test]
    fn a_held_key_keeps_the_context_it_went_down_in() {
        let mut latch = Latch::default();
        let esc = [vk(VK_ESCAPE)];
        assert_eq!(pad(&esc, OnFoot, &mut latch).buttons, MENU);
        assert_eq!(pad(&esc, Menu, &mut latch).buttons, MENU);
        assert_eq!(pad(&[], Menu, &mut latch), PadState::default());
        assert_eq!(pad(&esc, Menu, &mut latch).buttons, B);
    }

    #[test]
    fn no_key_drives_two_things_in_one_context() {
        for &context in ALL {
            let here: Vec<_> = ACTIONS.iter().filter(|a| a.contexts.contains(&context)).collect();
            for (i, a) in here.iter().enumerate() {
                for other in &here[i + 1..] {
                    assert!(a.key != other.key, "{} and {} share {:?} in {context:?}", a.id, other.id, a.key);
                }
            }
        }
    }

    #[test]
    fn letters_go_by_their_place() {
        // AZERTY: the key printed Z sits at the US W place and moves forward.
        assert_eq!(once(&[place(0x11, b'Z')], OnFoot).left_y, 1.0);
        let q = once(&[place(0x10, b'A')], OnFoot);
        assert_eq!((q.buttons, q.left_x), (RIGHT_SHOULDER, 0.0));
    }

    #[test]
    fn prompts_name_the_play_keys_in_play_and_the_menu_keys_on_menus() {
        let play = prompt_keys();
        assert_eq!(first(&play, PadControl::A), VK_SHIFT);
        assert_eq!(first(&play, PadControl::B), b'R');
        assert_eq!(first(&play, PadControl::Y), b'F');
        assert_eq!(first(&play, PadControl::LeftShoulder), VK_TAB);
        assert_eq!(first(&play, PadControl::RightShoulder), b'Q');
        assert_eq!(first(&play, PadControl::View), b'M');
        assert_eq!(first(&play, PadControl::RightTrigger), 1);
        let menu = menu_prompt_keys();
        assert_eq!(first(&menu, PadControl::A), VK_RETURN);
        assert_eq!(first(&menu, PadControl::B), VK_ESCAPE);
        assert_eq!(first(&menu, PadControl::LeftShoulder), b'Q');
        assert_eq!(first(&menu, PadControl::RightShoulder), b'E');
        assert_eq!(first(&menu, PadControl::Y), b'F');
    }

    #[test]
    fn rebinding_round_trips_the_file() {
        let mut all: Vec<Key> = ACTIONS.iter().map(|a| a.key).collect();
        let jump = ACTIONS.iter().position(|a| a.id == "jump").unwrap();
        all[jump] = Key::Place(0x2D); // X
        let text = to_file(&all);
        assert!(text.contains("jump = place:0x2d"), "{text}");
        let mut back: Vec<Key> = ACTIONS.iter().map(|a| a.key).collect();
        assert_eq!(from_file(&text, &mut back), 1);
        assert_eq!(back[jump], Key::Place(0x2D));
        assert_eq!(parse_key("vk:0x10"), Some(Key::Vk(VK_SHIFT)));
        assert_eq!(key_name(Key::Place(0x21)), "F");
        assert_eq!(key_name(Key::Vk(0x70)), "F1");
        assert_eq!(key_of(&place(0x21, b'F')), Key::Place(0x21));
        assert_eq!(key_of(&vk(0xA1)), Key::Vk(VK_SHIFT));
    }
}
