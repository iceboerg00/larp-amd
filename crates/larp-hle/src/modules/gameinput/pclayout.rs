//! A PC keyboard layout for mouse and keyboard (`LARP_MNK_LAYOUT=pc`), in place of
//! Darner's stand-in table and `bindings.ini` (`super::mnk`).
//!
//! The title reads a gamepad only, so every key still ends as a pad control. What
//! changes is that the keys are read by what is on the screen ([`Context`]): a menu,
//! on foot (also as a passenger), driving, or flying. In each context a key drives
//! one thing, and keys that mean something only in play (Shift, Ctrl, R, E) do
//! nothing on a menu, so Shift no longer confirms and R no longer backs out.
//!
//! What each pad control does in each context follows the title's own control
//! table (`uiSettingsGamepadControlsData`, standard layout, as larp-amd pull request
//! 917 reads it): on foot A sprints, X jumps, Y interacts, B is melee/reload, RB
//! covers, LS crouches; driving A is the handbrake, X the headlights, LS the horn, RB
//! the vehicle's weapon, D-pad left the radio; flying RT and LT are the throttle, X
//! and B yaw, the left stick pitches and rolls, LS the landing gear.
//!
//! The title's prompts are drawn once at the start with one key per control
//! (`larp_game::prompts::use_bound_keys`), so the key a prompt names
//! ([`prompt_keys`]) is one that drives that control in as many contexts as it can:
//! Enter is A and Backspace is B everywhere, F is Y, Tab is LB, C is RS, V is View,
//! P is Menu, the arrows are the D-pad.
//!
//! A key held while the context changes keeps the meaning it had when it went down
//! ([`Latch`]): Esc opens the pause menu on foot and is B on a menu, and the Esc that
//! opened it does not also back out of it.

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

/// A key: a letter by its place on the keyboard (set 1 scan code, the US letter
/// there), so the same keys are under the fingers on every layout; other keys by
/// their virtual key (Shift, Ctrl, Alt either side).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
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
const T: Key = Key::Place(0x14);
const P: Key = Key::Place(0x19);
const KEY_A: Key = Key::Place(0x1E);
const S: Key = Key::Place(0x1F);
const D: Key = Key::Place(0x20);
const F: Key = Key::Place(0x21);
const G: Key = Key::Place(0x22);
const H: Key = Key::Place(0x23);
const Z: Key = Key::Place(0x2C);
const C: Key = Key::Place(0x2E);
const V: Key = Key::Place(0x2F);

/// The same in every context: what a prompt names works wherever it is shown.
const EVERYWHERE: &[(Key, Out)] = &[
    (Key::Vk(VK_RETURN), Out::Button(A)),
    (Key::Vk(VK_BACK), Out::Button(B)),
    (F, Out::Button(Y)),
    (Key::Vk(VK_TAB), Out::Button(LEFT_SHOULDER)),
    (C, Out::Button(RIGHT_STICK)),
    (V, Out::Button(VIEW)),
    (P, Out::Button(MENU)),
    (Key::Vk(VK_UP), Out::Button(UP)),
    (Key::Vk(VK_DOWN), Out::Button(DOWN)),
    (Key::Vk(VK_LEFT), Out::Button(LEFT)),
    (Key::Vk(VK_RIGHT), Out::Button(RIGHT)),
];

/// Menus: Esc backs out, WASD move the stick (the map's cursor), Space is the
/// menu's X action, Q the next tab (Tab the previous), Page Up and Page Down the
/// triggers (the map's zoom). Shift, Ctrl, R and E do nothing.
const MENU_ONLY: &[(Key, Out)] = &[
    (Key::Vk(VK_ESCAPE), Out::Button(B)),
    (W, Out::MoveUp),
    (S, Out::MoveDown),
    (KEY_A, Out::MoveLeft),
    (D, Out::MoveRight),
    (Key::Vk(VK_SPACE), Out::Button(X)),
    (Q, Out::Button(RIGHT_SHOULDER)),
    (Key::Vk(VK_PRIOR), Out::Rt),
    (Key::Vk(VK_NEXT), Out::Lt),
];

/// On foot: WASD move, Shift sprints, Space jumps, E interacts, R is melee/reload,
/// Q covers, Ctrl crouches, T the phone, Z the radar, G detonates, Esc pauses. The
/// mouse fires and aims (`super::mnk`).
const ON_FOOT_ONLY: &[(Key, Out)] = &[
    (Key::Vk(VK_ESCAPE), Out::Button(MENU)),
    (W, Out::MoveUp),
    (S, Out::MoveDown),
    (KEY_A, Out::MoveLeft),
    (D, Out::MoveRight),
    (Key::Vk(VK_SHIFT), Out::Button(A)),
    (Key::Vk(VK_SPACE), Out::Button(X)),
    (E, Out::Button(Y)),
    (R, Out::Button(B)),
    (Q, Out::Button(RIGHT_SHOULDER)),
    (Key::Vk(VK_CONTROL), Out::Button(LEFT_STICK)),
    (T, Out::Button(UP)),
    (Z, Out::Button(DOWN)),
    (G, Out::Button(RIGHT)),
];

/// Driving: W and S are throttle and brake, A and D steer, Space the handbrake,
/// H the headlights, E the horn, Q the radio (D-pad left: tap indicates), Shift and
/// Ctrl lean (as in Darner), T the phone. The mouse buttons are the bumpers: left
/// the vehicle's weapon (`super::mnk`).
const DRIVING_ONLY: &[(Key, Out)] = &[
    (Key::Vk(VK_ESCAPE), Out::Button(MENU)),
    (W, Out::Rt),
    (S, Out::Lt),
    (KEY_A, Out::MoveLeft),
    (D, Out::MoveRight),
    (Key::Vk(VK_SPACE), Out::Button(A)),
    (H, Out::Button(X)),
    (E, Out::Button(LEFT_STICK)),
    (R, Out::Button(B)),
    (Q, Out::Button(LEFT)),
    (Key::Vk(VK_SHIFT), Out::MoveUp),
    (Key::Vk(VK_CONTROL), Out::MoveDown),
    (T, Out::Button(UP)),
];

/// Flying: W and S the throttle, A and D yaw, the number pad's 8, 5, 4 and 6
/// pitch and roll (the left stick), Space and the left mouse button the weapon,
/// G the landing gear, Q the radio, T the phone.
const FLYING_ONLY: &[(Key, Out)] = &[
    (Key::Vk(VK_ESCAPE), Out::Button(MENU)),
    (W, Out::Rt),
    (S, Out::Lt),
    (KEY_A, Out::Button(X)),
    (D, Out::Button(B)),
    (Key::Vk(VK_NUMPAD8), Out::MoveUp),
    (Key::Vk(VK_NUMPAD5), Out::MoveDown),
    (Key::Vk(VK_NUMPAD4), Out::MoveLeft),
    (Key::Vk(VK_NUMPAD6), Out::MoveRight),
    (Key::Vk(VK_SPACE), Out::Button(RIGHT_SHOULDER)),
    (G, Out::Button(LEFT_STICK)),
    (Q, Out::Button(LEFT)),
    (T, Out::Button(UP)),
];

fn only(context: Context) -> &'static [(Key, Out)] {
    match context {
        Context::Menu => MENU_ONLY,
        Context::OnFoot => ON_FOOT_ONLY,
        Context::Driving => DRIVING_ONLY,
        Context::Flying => FLYING_ONLY,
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

/// The keys' pad in `now`'s context.
pub(crate) fn pad(keys: &[KeyState], now: Context, latch: &mut Latch) -> PadState {
    let mut pad = PadState::default();
    let (mut up, mut down, mut left, mut right) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (key, context) in latch.update(keys, now) {
        for &(_, out) in EVERYWHERE.iter().chain(only(context)).filter(|(bound, _)| is(*bound, key)) {
            match out {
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

/// The key each prompt names (first choice first), for
/// `larp_game::prompts::use_bound_keys`: virtual keys as `bindings.ini` gives them
/// (letters as their US letter, the mouse buttons 1 and 2).
pub(crate) fn prompt_keys() -> Vec<(PadControl, Vec<u8>)> {
    vec![
        (PadControl::A, vec![VK_RETURN, VK_SHIFT]),
        (PadControl::B, vec![VK_BACK, b'R']),
        (PadControl::X, vec![VK_SPACE]),
        (PadControl::Y, vec![b'F', b'E']),
        (PadControl::LeftShoulder, vec![VK_TAB]),
        (PadControl::RightShoulder, vec![b'Q']),
        (PadControl::LeftStick, vec![VK_CONTROL]),
        (PadControl::RightStick, vec![b'C']),
        (PadControl::Menu, vec![b'P', VK_ESCAPE]),
        (PadControl::View, vec![b'V']),
        (PadControl::Up, vec![VK_UP]),
        (PadControl::Down, vec![VK_DOWN]),
        (PadControl::Left, vec![VK_LEFT]),
        (PadControl::Right, vec![VK_RIGHT]),
        (PadControl::LeftTrigger, vec![2]),
        (PadControl::RightTrigger, vec![1]),
        (PadControl::LeftStickLeft, vec![b'A']),
        (PadControl::LeftStickRight, vec![b'D']),
        (PadControl::LeftStickDown, vec![b'S']),
        (PadControl::LeftStickUp, vec![b'W']),
    ]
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

    const ALL: [Context; 4] = [Context::Menu, Context::OnFoot, Context::Driving, Context::Flying];

    #[test]
    fn driving_space_is_the_handbrake_h_the_lights_e_the_horn() {
        let keys = |k: KeyState| once(&[k], Context::Driving).buttons;
        assert_eq!(keys(vk(VK_SPACE)), A);
        assert_eq!(keys(place(0x23, b'H')), X);
        assert_eq!(keys(place(0x12, b'E')), LEFT_STICK);
        assert_eq!(keys(place(0x10, b'Q')), LEFT);
    }

    #[test]
    fn flying_w_and_s_throttle_a_and_d_yaw_the_numpad_steers() {
        let w = once(&[place(0x11, b'W')], Context::Flying);
        assert_eq!((w.right_trigger, w.left_y), (1.0, 0.0));
        assert_eq!(once(&[place(0x1E, b'A')], Context::Flying).buttons, X);
        assert_eq!(once(&[place(0x20, b'D')], Context::Flying).buttons, B);
        let pitch = once(&[vk(VK_NUMPAD8), vk(VK_NUMPAD4)], Context::Flying);
        assert_eq!((pitch.left_y, pitch.left_x), (1.0, -1.0));
        assert_eq!(once(&[place(0x22, b'G')], Context::Flying).buttons, LEFT_STICK);
    }

    #[test]
    fn shift_sprints_on_foot_and_does_not_confirm_on_a_menu() {
        assert_eq!(once(&[vk(0xA0)], Context::OnFoot).buttons, A);
        assert_eq!(once(&[vk(0xA0)], Context::Menu), PadState::default());
    }

    #[test]
    fn enter_and_backspace_are_a_and_b_everywhere() {
        for context in ALL {
            assert_eq!(once(&[vk(VK_RETURN)], context).buttons, A);
            assert_eq!(once(&[vk(VK_BACK)], context).buttons, B);
        }
    }

    #[test]
    fn r_and_e_do_nothing_on_a_menu() {
        let keys = [place(0x13, b'R'), place(0x12, b'E')];
        assert_eq!(once(&keys, Context::Menu), PadState::default());
        assert_eq!(once(&keys, Context::OnFoot).buttons, B | Y);
    }

    #[test]
    fn esc_pauses_in_play_and_backs_out_of_a_menu() {
        assert_eq!(once(&[vk(VK_ESCAPE)], Context::OnFoot).buttons, MENU);
        assert_eq!(once(&[vk(VK_ESCAPE)], Context::Menu).buttons, B);
    }

    #[test]
    fn a_held_key_keeps_the_context_it_went_down_in() {
        let mut latch = Latch::default();
        let esc = [vk(VK_ESCAPE)];
        assert_eq!(pad(&esc, Context::OnFoot, &mut latch).buttons, MENU);
        // The pause menu opened under the held Esc: still the pause button, not back.
        assert_eq!(pad(&esc, Context::Menu, &mut latch).buttons, MENU);
        // Let go and pressed again on the menu: back.
        assert_eq!(pad(&[], Context::Menu, &mut latch), PadState::default());
        assert_eq!(pad(&esc, Context::Menu, &mut latch).buttons, B);
    }

    #[test]
    fn driving_w_and_s_are_the_triggers_and_shift_leans() {
        let w = place(0x11, b'W');
        let on_foot = once(&[w], Context::OnFoot);
        assert_eq!((on_foot.left_y, on_foot.right_trigger), (1.0, 0.0));
        let driving = once(&[w, vk(0xA0)], Context::Driving);
        assert_eq!((driving.left_y, driving.right_trigger, driving.buttons), (1.0, 1.0, 0));
        assert_eq!(once(&[place(0x1F, b'S')], Context::Driving).left_trigger, 1.0);
    }

    #[test]
    fn no_key_drives_two_things_in_one_context() {
        for context in ALL {
            let all: Vec<_> = EVERYWHERE.iter().chain(only(context)).collect();
            for (i, (key, _)) in all.iter().enumerate() {
                assert!(
                    all[i + 1..].iter().all(|(other, _)| other != key),
                    "{key:?} bound twice in {context:?}"
                );
            }
        }
    }

    #[test]
    fn letters_go_by_their_place() {
        // AZERTY: the key printed Z sits at the US W place and moves forward.
        assert_eq!(once(&[place(0x11, b'Z')], Context::OnFoot).left_y, 1.0);
        // The key printed A on AZERTY sits at the US Q place: cover, not left.
        let q = once(&[place(0x10, b'A')], Context::OnFoot);
        assert_eq!((q.buttons, q.left_x), (RIGHT_SHOULDER, 0.0));
    }

    #[test]
    fn every_prompt_key_drives_its_control_on_foot() {
        // The first key each prompt names presses that control on foot.
        let letter_place = |l: u8| match l {
            b'R' => 0x13, b'F' => 0x21, b'Q' => 0x10, b'C' => 0x2E, b'P' => 0x19,
            b'V' => 0x2F, b'E' => 0x12, b'A' => 0x1E, b'D' => 0x20, b'S' => 0x1F, b'W' => 0x11,
            _ => 0,
        };
        let expect = [
            (PadControl::A, A), (PadControl::B, B), (PadControl::X, X), (PadControl::Y, Y),
            (PadControl::LeftShoulder, LEFT_SHOULDER), (PadControl::RightShoulder, RIGHT_SHOULDER),
            (PadControl::LeftStick, LEFT_STICK), (PadControl::RightStick, RIGHT_STICK),
            (PadControl::Menu, MENU), (PadControl::View, VIEW), (PadControl::Up, UP),
            (PadControl::Down, DOWN), (PadControl::Left, LEFT), (PadControl::Right, RIGHT),
        ];
        let keys = prompt_keys();
        for (control, bit) in expect {
            let first = keys.iter().find(|(c, _)| *c == control).unwrap().1[0];
            let key = if first.is_ascii_uppercase() { place(letter_place(first), first) } else { vk(first) };
            assert_eq!(once(&[key], Context::OnFoot).buttons, bit, "{control:?}");
        }
    }
}
