//! Narrow native `Settings -> Display` UI hook for larp-owned Display settings.
//!
//! Version-gated by executable BLAKE3 (`larp_game::hooks::DisplayMenu`) and
//! signature-checked via `larp_loader::detour` before any byte is written. On
//! unknown builds or mismatched prologues, [`install`] refuses cleanly and
//! leaves the title's UI untouched.
//!
//! Two groups: larp's Display options in `Settings -> Display`, and mouse and
//! keyboard's in `Settings -> Controller` (or the tab `LARP_MNK_MENU_TAB` names,
//! a tab ID as the log's `display_menu: tab` lines give them). Sensitivities are
//! the title's own sliders: their UI template is read from a native slider in the
//! title's item pool (none found: they are steppers).
//!
//! Every option surfaced here is read from and persisted through the existing
//! `larp_hle::settings` (`settings.ini`) path so changes stay synchronized
//! across tab switches, the F10 overlay, and restarts.

use std::collections::HashMap;
use std::ffi::{CString, c_char, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use larp_game::hooks::DisplayMenu;
use larp_game::settings::{SETTINGS, Setting};

/// Bounded synthetic GXT2 hash range reserved for our group/item labels and
/// descriptions (`SYNTH_HASH_BASE..SYNTH_HASH_END`). Any native hash outside
/// this narrow 256-slot window bypasses our lookup table completely and is
/// forwarded directly to the title's original `CTextDatabase::Lookup`.
const SYNTH_HASH_BASE: u32 = 0xAB10_0000;
const SYNTH_HASH_END: u32 = SYNTH_HASH_BASE + 0x0100;

/// Which Settings tab a group goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Display,
    /// `LARP_MNK_MENU_TAB`, else the Display tab.
    MouseAndKeyboard,
}

struct Group {
    title: &'static str,
    tab: Tab,
    entries: &'static [DisplayEntry],
}

/// Larp-owned Display settings surfaced in `Settings -> Display`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetKind {
    /// Native boolean toggle switch (`off_idx` = Off, `on_idx` = On).
    Toggle {
        off_idx: usize,
        on_idx: usize,
        default_on: bool,
    },
    /// Native integer stepper cycling `0 = default`, `1..=choices.len()`.
    /// Displays the active value name in the row label (e.g. `Frame-rate cap: 60`)
    /// and the full numbered legend in the right-pane description.
    Stepper,
    /// Native slider over the choices `1..=choices.len()` (the choice's number is
    /// the slider's); `default` is where it stands while the option is at default.
    Slider { default: i32 },
    /// A key of the PC layout ([`Binding`]): a native toggle row whose label names the
    /// key; pressing it waits for the next key (`larp_hle` `gameinput::mnk`).
    Binding,
}

/// What a [`WidgetKind::Binding`] row changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Binding {
    /// The PC layout action at this index.
    Action(usize),
    /// Every key back to its default.
    Reset,
}

/// A binding row's label changed (a key was taken, or a wait began): the title is
/// asked to sync the page from its UI thread at the next text lookup.
static NEEDS_SYNC: AtomicBool = AtomicBool::new(false);

/// `"<label>: <key>"` for a binding row, kept for the title to read (each text once).
fn binding_label(label: &str, binding: Binding) -> *const c_char {
    static TEXTS: std::sync::Mutex<Vec<(String, &'static std::ffi::CStr)>> = std::sync::Mutex::new(Vec::new());
    let text = match binding {
        Binding::Action(index) => {
            format!("{label}: {}", larp_hle::modules::gameinput::mnk::binding_key_name(index))
        }
        Binding::Reset => label.to_owned(),
    };
    let mut texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, c)) = texts.iter().find(|(t, _)| *t == text) {
        return c.as_ptr();
    }
    let Ok(c) = CString::new(text.clone()) else { return std::ptr::null() };
    let leaked: &'static std::ffi::CStr = Box::leak(c.into_boxed_c_str());
    texts.push((text, leaked));
    leaked.as_ptr()
}

/// The groups the PC layout's keys are shown in, after [`GROUPS`].
const BINDING_GROUPS: [(&str, &str); 4] = [
    ("ON FOOT", "KEYS: ON FOOT"),
    ("DRIVING", "KEYS: DRIVING"),
    ("FLYING", "KEYS: FLYING"),
    ("MENUS", "KEYS: MENUS"),
];

/// The UI template hash (`+0x34`) of the title's int sliders, read from a native
/// slider item once one is in the pool; `0` until then (sliders are steppers).
static SLIDER_TYPE: AtomicU32 = AtomicU32::new(0);

fn slider_type() -> u32 {
    SLIDER_TYPE.load(Ordering::Relaxed)
}

/// Whether `kind` is drawn as a native slider (and so its row label is plain).
fn drawn_as_slider(kind: WidgetKind) -> bool {
    matches!(kind, WidgetKind::Slider { .. }) && slider_type() != 0
}

/// The choice a slider stands at: the option's (`1..=max`), else its default.
fn slider_value(choice: Option<usize>, default: i32, max: i32) -> i32 {
    match choice {
        Some(c) if c >= 1 => (c as i32).min(max),
        _ => default,
    }
    .clamp(1, max.max(1))
}

#[derive(Clone, Copy, Debug)]
struct DisplayEntry {
    key: &'static str,
    kind: WidgetKind,
}

const DISPLAY_ENTRIES: &[DisplayEntry] = &[
    DisplayEntry { key: "upscaler", kind: WidgetKind::Stepper },
    DisplayEntry { key: "upscaler_mode", kind: WidgetKind::Stepper },
    DisplayEntry { key: "frame_generation", kind: WidgetKind::Stepper },
    DisplayEntry { key: "frame_generator", kind: WidgetKind::Stepper },
    DisplayEntry { key: "reflex", kind: WidgetKind::Stepper },
    DisplayEntry { key: "frame_rate", kind: WidgetKind::Stepper },
    DisplayEntry { key: "upscaler_sharpening", kind: WidgetKind::Stepper },
    DisplayEntry { key: "exposure", kind: WidgetKind::Stepper },
    DisplayEntry { key: "texture_detail", kind: WidgetKind::Stepper },
    DisplayEntry {
        key: "motion_blur",
        kind: WidgetKind::Toggle {
            off_idx: 1,
            on_idx: 2,
            default_on: true,
        },
    },
];

const SWITCH_TOGGLE: WidgetKind = WidgetKind::Toggle {
    off_idx: 1,
    on_idx: 2,
    default_on: false,
};

/// Mouse and keyboard (`larp_hle` `gameinput::mnk`), each live.
const MNK_ENTRIES: &[DisplayEntry] = &[
    DisplayEntry { key: "darner_mouse", kind: SWITCH_TOGGLE },
    DisplayEntry { key: "mnk_layout", kind: WidgetKind::Stepper },
    DisplayEntry { key: "mouse_camera", kind: WidgetKind::Stepper },
    DisplayEntry { key: "mouse_sensitivity", kind: WidgetKind::Slider { default: 10 } },
    DisplayEntry { key: "mouse_invert_y", kind: SWITCH_TOGGLE },
    DisplayEntry { key: "mnk_focus_single", kind: WidgetKind::Toggle { off_idx: 1, on_idx: 2, default_on: true } },
    DisplayEntry { key: "wheel_sensitivity", kind: WidgetKind::Slider { default: 10 } },
];

const GROUPS: &[Group] = &[
    Group { title: "LARP DISPLAY", tab: Tab::Display, entries: DISPLAY_ENTRIES },
    Group { title: "MOUSE & KEYBOARD", tab: Tab::MouseAndKeyboard, entries: MNK_ENTRIES },
];

/// A group as built: its title's text hash and the tab it goes in.
struct BuiltGroup {
    hash: u32,
    tab: Tab,
}

/// The tab ID in `LARP_MNK_MENU_TAB` (`0x8CB118F1` or decimal), if set.
fn mnk_tab_from_env(text: Option<&str>) -> Option<u32> {
    let t = text?.trim();
    let n = match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(&hex.replace('_', ""), 16).ok(),
        None => t.parse::<u32>().ok(),
    };
    n.filter(|&n| n != 0)
}

/// The tab ID a group goes in.
fn group_tab(tab: Tab, meta: &DisplayMenu, mnk_tab: Option<u32>) -> u32 {
    match tab {
        Tab::Display => meta.display_tab_id,
        Tab::MouseAndKeyboard => mnk_tab.unwrap_or(meta.controller_tab_id),
    }
}

struct ItemSpec {
    /// Index into the built groups ([`GROUPS`], then [`BINDING_GROUPS`]).
    group: usize,
    /// The setting (`""` for a binding row).
    key: &'static str,
    /// What a binding row changes.
    binding: Option<Binding>,
    /// A binding row's label without its key.
    binding_label: &'static str,
    kind: WidgetKind,
    item_id: u32,
    label_hash: u32,
    /// Alternate synthetic GXT2 hash resolving identically to `label_hash`;
    /// flipping `+0x1C` between the two via `notify_int` forces Scaleform to
    /// re-query `CTextDatabase::Lookup` and redraw the row label live.
    alt_label_hash: u32,
    desc_hash: u32,
    max_choice: i32,
    last_label_state: AtomicU64,
    /// Pre-formatted `"<Label>: <Value>"` strings indexed by choice (`0` = Default).
    /// Non-empty for `WidgetKind::Stepper`; looked up dynamically in `hook_text_lookup`.
    value_labels: Vec<CString>,
}

struct HookState {
    base: usize,
    meta: DisplayMenu,
    texts: HashMap<u32, CString>,
    groups: Vec<BuiltGroup>,
    items: Vec<ItemSpec>,
    /// `LARP_MNK_MENU_TAB`.
    mnk_tab: Option<u32>,
}

/// Tabs whose items were written to [`note`].
static DUMPED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Tab IDs already logged.
static TABS_SEEN: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

static STATE: OnceLock<HookState> = OnceLock::new();
static ORIG_LOAD_CATEGORY: AtomicUsize = AtomicUsize::new(0);
static ORIG_TEXT_LOOKUP: AtomicUsize = AtomicUsize::new(0);
/// The text database and flag of the title's last native lookup, for [`native_text`].
static LAST_TEXT_CTX: AtomicUsize = AtomicUsize::new(0);
static LAST_TEXT_FLAG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A native text by its hash, as the title last looked one up (for the dump).
fn native_text(hash: u32) -> Option<String> {
    let orig = ORIG_TEXT_LOOKUP.load(Ordering::Acquire);
    let ctx = LAST_TEXT_CTX.load(Ordering::Relaxed);
    if orig == 0 || ctx == 0 || hash == 0 {
        return None;
    }
    // SAFETY: the detour's trampoline, with a database the title passed it; on the UI thread.
    let text = unsafe {
        let f: TextLookupFn = std::mem::transmute(orig);
        f(ctx as *mut c_void, hash, LAST_TEXT_FLAG.load(Ordering::Relaxed))
    };
    // SAFETY: the title's NUL-terminated text, or null.
    (!text.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy().chars().take(60).collect())
}

/// The template of the Control Scheme tab's rows that carry no value (the item dump:
/// class 0x061C6460, no inner object): tried for rows that are only pressed.
const BUTTON_ROW_TEMPLATE: u32 = 0x9933_7444;

/// The UI template binding rows use: the toggle's (with its switch), or one set in
/// `LARP_BIND_ROW_TEMPLATE` (hex) to try another of the title's row kinds.
fn bind_row_template(toggle: u32) -> u32 {
    static T: std::sync::LazyLock<Option<u32>> = std::sync::LazyLock::new(|| {
        let v = std::env::var("LARP_BIND_ROW_TEMPLATE").ok()?;
        u32::from_str_radix(v.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
    });
    T.unwrap_or(toggle)
}

static VTABLES_INIT: AtomicBool = AtomicBool::new(false);
static mut CUSTOM_TOGGLE_MAIN_VT: [usize; 10] = [0; 10];
static mut CUSTOM_TOGGLE_INNER_VT: [usize; 2] = [0; 2];
static mut CUSTOM_INT_MAIN_VT: [usize; 10] = [0; 10];
static mut CUSTOM_INT_INNER_VT: [usize; 2] = [0; 2];
static mut CUSTOM_SLIDER_MAIN_VT: [usize; 10] = [0; 10];
static mut CUSTOM_SLIDER_INNER_VT: [usize; 2] = [0; 2];
static mut CUSTOM_BIND_MAIN_VT: [usize; 10] = [0; 10];
static mut CUSTOM_BIND_INNER_VT: [usize; 2] = [0; 2];

type LoadCategoryFn = unsafe extern "C" fn(*mut c_void, *const u32);
type TextLookupFn = unsafe extern "C" fn(*mut c_void, u32, u8) -> *const c_char;
type FindOrCreateGroupFn = unsafe extern "C" fn(*mut c_void, *const [u32; 2]) -> *mut c_void;
type CountVisibleRowsFn = unsafe extern "C" fn(*mut c_void, *mut u32) -> u32;
type SetRowCountFn = unsafe extern "C" fn(*mut c_void, u32);
type SetObservableCountFn = unsafe extern "C" fn(*mut c_void, u32, u8);
type GrowItemArrayFn = unsafe extern "C" fn(*mut c_void, u32);
type PoolRegisterAllocFn = unsafe extern "C" fn(*mut c_void, *mut c_void);
type NotifyIntFn = unsafe extern "C" fn(*mut i32, i32, *mut c_void, u32);
type PostSettingsSyncFn = unsafe extern "C" fn(*mut c_void);

/// Scaleform / UI data-model property hashes for `CSettingsItem::NotifyInt`.
const PROP_LABEL_HASH: u32 = 0xACEC_22BE;
const PROP_VALUE: u32 = 0xF4E5_3011;
const PROP_STEP_INDEX: u32 = 0x3DBC_F2F4;
const PROP_MAX_STEP_INDEX: u32 = 0x3790_F4F2;

/// Minimum byte size of a `CSettingsItem` pool slot required by `build_item`
/// (writes up through `+0x7C..+0x80` for stepper items).
const MIN_ITEM_SLOT_BYTES: usize = 0x80;
/// Sentinel free-list head indicating the title's item pool is exhausted.
const POOL_EMPTY_HEAD: u32 = 0x1FFFE;

/// Validates the live pool header before any free-list CAS or counter mutation.
fn validate_pool_header(storage: usize, elem_size: usize, capacity: u32, next_arr: usize) -> bool {
    storage != 0
        && next_arr != 0
        && elem_size >= MIN_ITEM_SLOT_BYTES
        && capacity > 0
        && capacity <= POOL_EMPTY_HEAD
}

/// Validates a free-list head index against the pool's capacity before indexing
/// `next_arr` or mutating `free_head`.
fn validate_slot_index(head: u32, capacity: u32) -> bool {
    head != POOL_EMPTY_HEAD && head < capacity
}

/// Capitalizes the first ASCII letter of a choice name for inline display.
fn format_choice_name(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {
            let mut s = String::with_capacity(text.len());
            s.push(first.to_ascii_uppercase());
            s.push_str(chars.as_str());
            s
        }
        _ => text.to_owned(),
    }
}

/// Returns the localized label for `def` via `larp_core::i18n`, falling back
/// to the built-in English `def.label`.
fn localized_label(def: &Setting) -> String {
    let key = format!("setting.{}.label", def.key);
    larp_core::i18n::lookup(&key).unwrap_or(def.label).to_owned()
}

/// Returns the localized description for `def` via `larp_core::i18n`, falling
/// back to the built-in English `def.about`.
fn localized_about(def: &Setting) -> String {
    let key = format!("setting.{}.about", def.key);
    larp_core::i18n::lookup(&key).unwrap_or(def.about).to_owned()
}

/// Formats a concise right-pane description directly from `larp_game::settings::Setting`
/// using the active `larp_core::i18n` locale.
fn format_description(def: &Setting, kind: WidgetKind) -> String {
    let about = localized_about(def);
    match kind {
        WidgetKind::Toggle { .. } | WidgetKind::Slider { .. } | WidgetKind::Binding => about,
        WidgetKind::Stepper => {
            let default_word = larp_core::i18n::text("menu.value.default");
            let mut choices = Vec::with_capacity(def.choices.len() + 1);
            choices.push(format!("1={default_word}"));
            for (i, ch) in def.choices.iter().enumerate() {
                let text = larp_hle::settings::display_choice(def.target, ch.text);
                choices.push(format!("{}={text}", i + 2));
            }
            if about.is_empty() {
                choices.join(", ")
            } else {
                format!("{} — {about}", choices.join(", "))
            }
        }
    }
}

/// Builds the immutable text table and item specs from `SETTINGS` using the
/// active `larp_core::i18n` locale.
fn build_catalog() -> (HashMap<u32, CString>, Vec<BuiltGroup>, Vec<ItemSpec>) {
    let mut texts = HashMap::new();
    let mut next_hash = SYNTH_HASH_BASE;
    let mut alloc_text = |s: &str| -> u32 {
        let h = next_hash;
        next_hash += 1;
        if let Ok(c) = CString::new(s) {
            texts.insert(h, c);
        }
        h
    };

    let default_label = format_choice_name(larp_core::i18n::text("menu.value.default"));
    let groups: Vec<BuiltGroup> = GROUPS
        .iter()
        .map(|g| BuiltGroup { hash: alloc_text(g.title), tab: g.tab })
        .collect();
    let mut items = Vec::new();
    let entries = GROUPS
        .iter()
        .enumerate()
        .flat_map(|(gi, g)| g.entries.iter().map(move |e| (gi, e)));
    for (idx, (group, entry)) in entries.enumerate() {
        let Some(def) = SETTINGS.iter().find(|s| s.key == entry.key) else {
            continue;
        };
        let label = localized_label(def);
        let label_hash = alloc_text(&label);
        let alt_label_hash = alloc_text(&label);
        let desc = format_description(def, entry.kind);
        let desc_hash = alloc_text(&desc);
        let value_labels = match entry.kind {
            WidgetKind::Toggle { .. } | WidgetKind::Binding => Vec::new(),
            // A slider's labels are only used while no native slider template is known.
            WidgetKind::Stepper | WidgetKind::Slider { .. } => {
                let mut v = Vec::with_capacity(def.choices.len() + 1);
                if let Ok(c) = CString::new(format!("{label}: {default_label}")) {
                    v.push(c);
                }
                for ch in def.choices {
                    let choice_text = larp_hle::settings::display_choice(def.target, ch.text);
                    let s = format!("{label}: {}", format_choice_name(&choice_text));
                    if let Ok(c) = CString::new(s) {
                        v.push(c);
                    }
                }
                v
            }
        };
        items.push(ItemSpec {
            group,
            key: entry.key,
            binding: None,
            binding_label: "",
            kind: entry.kind,
            item_id: SYNTH_HASH_BASE + 0x1000 + idx as u32,
            label_hash,
            alt_label_hash,
            desc_hash,
            max_choice: def.choices.len() as i32,
            last_label_state: AtomicU64::new(u64::MAX),
            value_labels,
        });
    }

    // The PC layout's keys, a group per context; a reset row first.
    let mut groups = groups;
    let first_binding_group = groups.len();
    for (_, title) in BINDING_GROUPS {
        groups.push(BuiltGroup { hash: alloc_text(title), tab: Tab::MouseAndKeyboard });
    }
    let binding_desc = alloc_text(
        "PC layout only. Press Enter, then the key you want; Esc keeps the old one. A key another action has in the same place is swapped.",
    );
    let reset_desc = alloc_text("Every PC layout key back to its GTA V style default.");
    let mut rows: Vec<(usize, Binding, &'static str, u32)> =
        vec![(first_binding_group, Binding::Reset, "Reset all keys to default", reset_desc)];
    for row in larp_hle::modules::gameinput::mnk::binding_rows() {
        let Some(g) = BINDING_GROUPS.iter().position(|(name, _)| *name == row.group) else { continue };
        rows.push((first_binding_group + g, Binding::Action(row.index), row.label, binding_desc));
    }
    // Rows in their groups' order.
    rows.sort_by_key(|row| row.0);
    let first_id = items.len();
    for (n, (group, binding, label, desc_hash)) in rows.into_iter().enumerate() {
        let label_hash = alloc_text(label);
        let alt_label_hash = alloc_text(label);
        items.push(ItemSpec {
            group,
            key: "",
            binding: Some(binding),
            binding_label: label,
            kind: WidgetKind::Binding,
            item_id: SYNTH_HASH_BASE + 0x1000 + (first_id + n) as u32,
            label_hash,
            alt_label_hash,
            desc_hash,
            max_choice: 1,
            last_label_state: AtomicU64::new(u64::MAX),
            value_labels: Vec::new(),
        });
    }

    (texts, groups, items)
}

/// Maps a `larp_hle::settings` choice index to a native toggle boolean.
fn choice_to_toggle(choice: Option<usize>, off_idx: usize, on_idx: usize, default_on: bool) -> bool {
    match choice {
        Some(v) if v == on_idx => true,
        Some(v) if v == off_idx => false,
        _ => default_on,
    }
}

/// Installs the narrow `Settings -> Display` hook on known builds whose
/// function prologues match the checked signatures. Refuses cleanly otherwise.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(meta) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.display_menu) else {
        tracing::debug!("display_menu: no checked offsets for this build; skipping");
        return;
    };
    if STATE.get().is_some() {
        return;
    }

    let (texts, groups, items) = build_catalog();
    let mnk_tab = mnk_tab_from_env(std::env::var("LARP_MNK_MENU_TAB").ok().as_deref());
    if items.is_empty() {
        return;
    }

    // Install text lookup detour first; if its prologue does not match, refuse
    // cleanly before touching `LoadCategory`.
    let tl = &meta.text_lookup;
    // SAFETY: `meta` belongs to this exact build hash, mapped at `base`, and no
    // title thread runs yet; `larp_loader::detour` verifies the prologue bytes.
    if let Err(e) = unsafe {
        larp_loader::detour(
            base + tl.rva,
            tl.entry,
            tl.rip_relative,
            hook_text_lookup as *const () as usize,
            &ORIG_TEXT_LOOKUP,
        )
    } {
        tracing::warn!(
            "display_menu: text lookup at title+{:#x} refused ({e}); native Display group disabled",
            tl.rva
        );
        return;
    }

    let lc = &meta.load_category;
    // SAFETY: as above.
    if let Err(e) = unsafe {
        larp_loader::detour(
            base + lc.rva,
            lc.entry,
            lc.rip_relative,
            hook_load_category as *const () as usize,
            &ORIG_LOAD_CATEGORY,
        )
    } {
        tracing::warn!(
            "display_menu: load_category at title+{:#x} refused ({e}); native Display group disabled",
            lc.rva
        );
        return;
    }

    let count = items.len();
    let _ = STATE.set(HookState {
        base,
        meta,
        texts,
        groups,
        items,
        mnk_tab,
    });
    tracing::info!(
        "display_menu: hooked Settings ({count} larp options; mouse and keyboard in tab {:#010x}{})",
        group_tab(Tab::MouseAndKeyboard, &meta, mnk_tab),
        if mnk_tab.is_some() { ", LARP_MNK_MENU_TAB" } else { ", the Display tab" }
    );
}

/// Resolves a synthetic GXT2 text hash from our bounded catalog range
/// (`SYNTH_HASH_BASE..SYNTH_HASH_END`), returning `None` for any native or
/// unallocated hash so callers forward to the title's original `CTextDatabase::Lookup`.
fn lookup_synthetic_text(
    texts: &HashMap<u32, CString>,
    items: &[ItemSpec],
    hash: u32,
    choice_for_key: impl Fn(&str) -> Option<usize>,
) -> Option<*const c_char> {
    if !(SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&hash) {
        return None;
    }
    if let Some(spec) = items
        .iter()
        .find(|it| it.label_hash == hash || it.alt_label_hash == hash)
    {
        if let Some(binding) = spec.binding {
            let text = binding_label(spec.binding_label, binding);
            return (!text.is_null()).then_some(text);
        }
        if drawn_as_slider(spec.kind) {
            return texts.get(&spec.label_hash).map(|c| c.as_ptr());
        }
        if !spec.value_labels.is_empty() {
            let idx = choice_for_key(spec.key)
                .unwrap_or(0)
                .min(spec.value_labels.len() - 1);
            return Some(spec.value_labels[idx].as_ptr());
        }
    }
    texts.get(&hash).map(|c| c.as_ptr())
}

/// Dispatches a `CTextDatabase::Lookup` call: only hashes inside
/// `SYNTH_HASH_BASE..SYNTH_HASH_END` that exist in our catalog are answered
/// synthetically; every other hash (including native hashes `>= SYNTH_HASH_END`)
/// is forwarded to `orig`.
fn dispatch_text_lookup(
    texts: &HashMap<u32, CString>,
    items: &[ItemSpec],
    hash: u32,
    choice_for_key: impl Fn(&str) -> Option<usize>,
    orig: impl FnOnce() -> *const c_char,
) -> *const c_char {
    if let Some(ptr) = lookup_synthetic_text(texts, items, hash, choice_for_key) {
        return ptr;
    }
    orig()
}

unsafe extern "C" fn hook_text_lookup(ctx: *mut c_void, hash: u32, flag: u8) -> *const c_char {
    let call_orig = || {
        let orig = ORIG_TEXT_LOOKUP.load(Ordering::Acquire);
        if orig != 0 {
            // SAFETY: trampoline produced by `larp_loader::detour` for this exact signature.
            let f: TextLookupFn = unsafe { std::mem::transmute(orig) };
            unsafe { f(ctx, hash, flag) }
        } else {
            std::ptr::null()
        }
    };
    if !(SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&hash) && !ctx.is_null() {
        LAST_TEXT_CTX.store(ctx as usize, Ordering::Relaxed);
        LAST_TEXT_FLAG.store(flag, Ordering::Relaxed);
    }
    if NEEDS_SYNC.load(Ordering::Relaxed)
        && !larp_hle::modules::gameinput::mnk::rebinding()
        && NEEDS_SYNC.swap(false, Ordering::AcqRel)
        && let Some(st) = STATE.get()
    {
        // SAFETY: the title's UI thread (its text lookup), as for a native change.
        unsafe {
            let post_sync: PostSettingsSyncFn = std::mem::transmute(st.base + st.meta.post_settings_sync);
            post_sync(std::ptr::null_mut());
        }
    }
    if (SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&hash) {
        if let Some(st) = STATE.get() {
            return dispatch_text_lookup(
                &st.texts,
                &st.items,
                hash,
                larp_hle::settings::get_setting_choice,
                call_orig,
            );
        }
    }
    let text = call_orig();
    note_input_text(hash, text);
    text
}

/// For a test run: each of the title's texts that names an input (its markup
/// between `~`, `<` or `{`), once per hash, into `display_menu.txt`.
fn note_input_text(hash: u32, text: *const c_char) {
    static SEEN: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    if text.is_null() {
        return;
    }
    // SAFETY: the title's own text, NUL-terminated, alive for the lookup.
    let bytes = unsafe { std::ffi::CStr::from_ptr(text) }.to_bytes();
    let has_markup = bytes.windows(2).any(|w| matches!(w, [b'~', c] | [b'<', c] | [b'{', c] if c.is_ascii_alphanumeric()));
    if !has_markup {
        return;
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.len() >= 400 || seen.contains(&hash) {
        return;
    }
    seen.push(hash);
    drop(seen);
    note(&format!("text {hash:#010x}: {}", String::from_utf8_lossy(&bytes[..bytes.len().min(300)])));
}

unsafe extern "C" fn custom_noop_init(_this: *mut c_void) {}

unsafe extern "C" fn custom_always_visible(this: *mut c_void) -> u8 {
    if !this.is_null() {
        // SAFETY: `this` is a valid `CSettingsItem` slot; `+0x38` is visibility state.
        unsafe { (this as *mut u8).add(0x38).write(0) };
    }
    1
}

unsafe extern "C" fn custom_noop_sync(_this: *mut c_void, _ctx: *mut c_void) {}

/// Live `Sync(this, ctx)` handler for `WidgetKind::Stepper` items: notifies
/// Scaleform of `Value` (`+0x68`), `Index` (`+0x78` = `cur - min`), `MaxIndex`
/// (`+0x7C` = `max - min`), and flips `+0x1C` (`label_hash`) whenever the active
/// choice changes so both the `N / M` counter and `"<Label>: <Value>"` update live.
unsafe extern "C" fn custom_sync_stepper(this: *mut c_void, ctx: *mut c_void) {
    if this.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `this` is a valid synthesized `CSettingsItem` stepper slot.
    unsafe {
        let addr = this as usize;
        let item_id = ((addr + 0x58) as *const u32).read_unaligned();
        let Some(spec) = st.items.iter().find(|it| it.item_id == item_id) else {
            return;
        };
        let min_v = ((addr + 0x6C) as *const i32).read_unaligned();
        let max_v = ((addr + 0x70) as *const i32).read_unaligned().max(min_v);
        let choice = larp_hle::settings::get_setting_choice(spec.key);
        let cur = match spec.kind {
            WidgetKind::Slider { default } if drawn_as_slider(spec.kind) => slider_value(choice, default, max_v),
            _ => choice
                .map(|v| (v as i32).clamp(min_v, max_v))
                .unwrap_or_else(|| ((addr + 0x68) as *const i32).read_unaligned().clamp(min_v, max_v)),
        };
        let idx = (cur - min_v).max(0);
        let max_idx = (max_v - min_v).max(0);

        let notify_int: NotifyIntFn = std::mem::transmute(st.base + st.meta.notify_int);
        notify_int((addr + 0x68) as *mut i32, cur, ctx, PROP_VALUE);
        notify_int((addr + 0x78) as *mut i32, idx, ctx, PROP_STEP_INDEX);
        notify_int((addr + 0x7C) as *mut i32, max_idx, ctx, PROP_MAX_STEP_INDEX);

        let state_key = cur as u64;
        let prev = spec.last_label_state.swap(state_key, Ordering::AcqRel);
        if !drawn_as_slider(spec.kind) && prev != u64::MAX && prev != state_key {
            let cur_hash = ((addr + 0x1C) as *const u32).read_unaligned();
            let next_hash = if cur_hash == spec.label_hash {
                spec.alt_label_hash
            } else {
                spec.label_hash
            };
            notify_int((addr + 0x1C) as *mut i32, next_hash as i32, ctx, PROP_LABEL_HASH);
        }
    }
}

unsafe extern "C" fn on_custom_toggle(inner: *mut c_void) {
    if inner.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `inner` is `item + 0x60`; `item + 0x58` holds our `item_id`,
    // and `inner + 0x08` holds the updated boolean byte.
    let (item_id, val) = unsafe {
        let item = (inner as usize).wrapping_sub(0x60);
        let id = ((item + 0x58) as *const u32).read_unaligned();
        let v = ((inner as usize + 0x08) as *const u8).read_unaligned();
        (id, v != 0)
    };
    if let Some(spec) = st.items.iter().find(|it| it.item_id == item_id) {
        if let WidgetKind::Toggle { off_idx, on_idx, .. } = spec.kind {
            let target = if val { on_idx } else { off_idx };
            let _ = larp_hle::settings::set_setting_choice(spec.key, target);
        }
    }
}

/// A binding row's `Sync`: its label is re-asked when the key it names changed, and
/// its switch is kept off.
unsafe extern "C" fn custom_sync_binding(this: *mut c_void, ctx: *mut c_void) {
    if this.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `this` is a synthesized binding slot (a toggle's layout).
    unsafe {
        let addr = this as usize;
        let item_id = ((addr + 0x58) as *const u32).read_unaligned();
        let Some(spec) = st.items.iter().find(|it| it.item_id == item_id) else { return };
        let Some(binding) = spec.binding else { return };
        ((addr + 0x68) as *mut u8).write(0);
        let text = binding_label(spec.binding_label, binding) as u64;
        let prev = spec.last_label_state.swap(text, Ordering::AcqRel);
        if prev != u64::MAX && prev != text {
            let cur_hash = ((addr + 0x1C) as *const u32).read_unaligned();
            let next_hash = if cur_hash == spec.label_hash { spec.alt_label_hash } else { spec.label_hash };
            let notify_int: NotifyIntFn = std::mem::transmute(st.base + st.meta.notify_int);
            notify_int((addr + 0x1C) as *mut i32, next_hash as i32, ctx, PROP_LABEL_HASH);
        }
    }
}

/// A binding row pressed: wait for its key (or reset them all).
unsafe extern "C" fn on_custom_binding(inner: *mut c_void) {
    if inner.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `inner` is `item + 0x60`; `item + 0x58` holds our `item_id`.
    let item_id = unsafe { (((inner as usize).wrapping_sub(0x60) + 0x58) as *const u32).read_unaligned() };
    let Some(binding) = st.items.iter().find(|it| it.item_id == item_id).and_then(|it| it.binding) else {
        return;
    };
    match binding {
        Binding::Action(index) => larp_hle::modules::gameinput::mnk::start_rebind(index),
        Binding::Reset => larp_hle::modules::gameinput::mnk::reset_bindings(),
    }
    NEEDS_SYNC.store(true, Ordering::Release);
    // SAFETY: called on the UI thread, as the native toggle's change is.
    unsafe {
        let post_sync: PostSettingsSyncFn = std::mem::transmute(st.base + st.meta.post_settings_sync);
        post_sync(std::ptr::null_mut());
    }
}

unsafe extern "C" fn on_custom_stepper(inner: *mut c_void) {
    if inner.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `inner` is `item + 0x60`; `item + 0x58` holds our `item_id`,
    // and `inner + 0x08` holds the updated `i32` choice index.
    let (item_id, val) = unsafe {
        let item = (inner as usize).wrapping_sub(0x60);
        let id = ((item + 0x58) as *const u32).read_unaligned();
        let v = ((inner as usize + 0x08) as *const i32).read_unaligned();
        (id, v)
    };
    if val >= 0 {
        if let Some(spec) = st.items.iter().find(|it| it.item_id == item_id) {
            let max_idx = larp_hle::settings::setting_choice_count(spec.key)
                .map(|c| c.saturating_sub(1))
                .unwrap_or(spec.max_choice.max(0) as usize);
            let clamped = (val as usize).min(max_idx);
            let _ = larp_hle::settings::set_setting_choice(spec.key, clamped);
            // SAFETY: called on the UI thread, same as native `INT_ON_CHANGE`;
            // dispatches `PAUSE_PAGE_SETTINGS` sync so `N / M` and label update immediately.
            unsafe {
                let post_sync: PostSettingsSyncFn =
                    std::mem::transmute(st.base + st.meta.post_settings_sync);
                post_sync(std::ptr::null_mut());
            }
        }
    }
}

unsafe fn init_custom_vtables(base: usize, meta: &DisplayMenu) {
    if VTABLES_INIT.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: `meta.vt_*` are checked offsets inside the mapped title image;
    // initialized once before any synthesized item is returned to the UI.
    unsafe {
        let src_t_main = (base + meta.vt_toggle_main) as *const usize;
        let src_t_inner = (base + meta.vt_toggle_inner) as *const usize;
        for i in 0..10 {
            CUSTOM_TOGGLE_MAIN_VT[i] = src_t_main.add(i).read();
        }
        CUSTOM_TOGGLE_MAIN_VT[7] = custom_noop_init as *const () as usize;
        CUSTOM_TOGGLE_MAIN_VT[8] = custom_always_visible as *const () as usize;
        CUSTOM_TOGGLE_MAIN_VT[9] = custom_noop_sync as *const () as usize;

        CUSTOM_TOGGLE_INNER_VT[0] = src_t_inner.add(0).read();
        CUSTOM_TOGGLE_INNER_VT[1] = on_custom_toggle as *const () as usize;

        for i in 0..10 {
            CUSTOM_BIND_MAIN_VT[i] = src_t_main.add(i).read();
        }
        CUSTOM_BIND_MAIN_VT[7] = custom_noop_init as *const () as usize;
        CUSTOM_BIND_MAIN_VT[8] = custom_always_visible as *const () as usize;
        CUSTOM_BIND_MAIN_VT[9] = custom_sync_binding as *const () as usize;
        CUSTOM_BIND_INNER_VT[0] = src_t_inner.add(0).read();
        CUSTOM_BIND_INNER_VT[1] = on_custom_binding as *const () as usize;

        let src_i_main = (base + meta.vt_int_main) as *const usize;
        let src_i_inner = (base + meta.vt_int_inner) as *const usize;
        for i in 0..10 {
            CUSTOM_INT_MAIN_VT[i] = src_i_main.add(i).read();
        }
        CUSTOM_INT_MAIN_VT[7] = custom_noop_init as *const () as usize;
        CUSTOM_INT_MAIN_VT[8] = custom_always_visible as *const () as usize;
        CUSTOM_INT_MAIN_VT[9] = custom_sync_stepper as *const () as usize;

        CUSTOM_INT_INNER_VT[0] = src_i_inner.add(0).read();
        CUSTOM_INT_INNER_VT[1] = on_custom_stepper as *const () as usize;

        // Sliders: the title's own slider class, with the stepper's callbacks.
        let src_s_main = (base + meta.vt_slider_main) as *const usize;
        let src_s_inner = (base + meta.vt_slider_inner) as *const usize;
        for i in 0..10 {
            CUSTOM_SLIDER_MAIN_VT[i] = src_s_main.add(i).read();
        }
        CUSTOM_SLIDER_MAIN_VT[7] = custom_noop_init as *const () as usize;
        CUSTOM_SLIDER_MAIN_VT[8] = custom_always_visible as *const () as usize;
        CUSTOM_SLIDER_MAIN_VT[9] = custom_sync_stepper as *const () as usize;
        CUSTOM_SLIDER_INNER_VT[0] = src_s_inner.add(0).read();
        CUSTOM_SLIDER_INNER_VT[1] = on_custom_stepper as *const () as usize;
        SLIDER_TYPE.store(meta.slider_type_hash, Ordering::Relaxed);
    }
}

unsafe fn pool_alloc_from_header(
    pool: usize,
    register_alloc: Option<PoolRegisterAllocFn>,
) -> Option<*mut u8> {
    if pool == 0 {
        return None;
    }
    // SAFETY: validates `storage`, `elem_size`, `capacity`, and `next_arr`
    // before mutating the free-list head or incrementing the pool count.
    unsafe {
        let storage = *(pool as *const usize);
        let elem_size = *((pool + 0x08) as *const u32) as usize;
        let capacity = *((pool + 0x0C) as *const u32);
        let next_arr = *((pool + 0x28) as *const usize);
        if !validate_pool_header(storage, elem_size, capacity, next_arr) {
            return None;
        }
        let next_arr_ptr = next_arr as *mut u32;
        let free_head_ptr = (pool + 0x20) as *const AtomicUsize;
        let slot_idx: u32;
        loop {
            let cur = (*free_head_ptr).load(Ordering::Acquire);
            let head = (cur & 0xFFFF_FFFF) as u32;
            if !validate_slot_index(head, capacity) {
                return None;
            }
            let next_entry = next_arr_ptr.add(head as usize).read() & 0x1FFFF;
            if next_entry != POOL_EMPTY_HEAD && next_entry >= capacity {
                return None;
            }
            let new_val = (cur & 0xFFFF_FFFF_0000_0000) | (next_entry as usize);
            if (*free_head_ptr)
                .compare_exchange(cur, new_val, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                slot_idx = head;
                break;
            }
        }
        let offset = (slot_idx as usize).checked_mul(elem_size)?;
        let ptr_addr = storage.checked_add(offset)?;
        let count_ptr = (pool + 0x10) as *const AtomicU32;
        (*count_ptr).fetch_add(1, Ordering::AcqRel);
        let flag = *((pool + 0x30) as *const u32);
        let slot_entry = next_arr_ptr.add(slot_idx as usize);
        slot_entry.write(slot_entry.read() | flag);

        let ptr = ptr_addr as *mut u8;
        let tracker = *((pool + 0x18) as *const usize);
        if tracker != 0 {
            if let Some(reg_fn) = register_alloc {
                reg_fn(pool as *mut c_void, ptr as *mut c_void);
            }
        }
        std::ptr::write_bytes(ptr, 0, elem_size);
        Some(ptr)
    }
}

/// Appends to `logs\display_menu.txt` beside the package's `bin` (the log has
/// dropped this module's lines before).
fn note(text: &str) {
    use std::io::Write;
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.parent()?.join("logs"))) else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("display_menu.txt")) {
        let _ = writeln!(f, "{text}");
    }
}

/// The UI template the title's int sliders use: the `+0x34` most of the native
/// items with the int item's vtable carry (steppers carry 0). Writes every kind of
/// item in the pool to [`note`] (vtable, template, the fields an int item has), so
/// the slider can be told apart when it is another kind.
///
/// # Safety
/// `base` the mapped title, `meta` its checked offsets; on the UI thread.
unsafe fn find_slider_type(base: usize, meta: &DisplayMenu, tab: u32) -> Option<u32> {
    // SAFETY: the pool's header is validated before any slot is read; only used
    // slots (their flag set in `next_arr`) inside `storage` are read.
    unsafe {
        let pool = *((base + meta.item_pool) as *const usize);
        if pool == 0 {
            note(&format!("tab {tab:#010x}: no item pool"));
            return None;
        }
        let storage = *(pool as *const usize);
        let elem_size = *((pool + 0x08) as *const u32) as usize;
        let capacity = *((pool + 0x0C) as *const u32);
        let next_arr = *((pool + 0x28) as *const usize);
        let flag = *((pool + 0x30) as *const u32);
        if !validate_pool_header(storage, elem_size, capacity, next_arr) || flag == 0 {
            note(&format!(
                "tab {tab:#010x}: pool header refused (elem {elem_size:#x}, capacity {capacity}, flag {flag:#x})"
            ));
            return None;
        }
        // (vtable, template) -> count, samples of (label, words at +0x60..+0x80)
        let mut kinds: Vec<((usize, u32), u32, Vec<(u32, [u32; 8])>)> = Vec::new();
        let mut used = 0u32;
        for i in 0..capacity.min(0x4000) as usize {
            if (next_arr as *const u32).add(i).read() & flag == 0 {
                continue;
            }
            used += 1;
            let item = storage + i * elem_size;
            let vt = (item as *const usize).read();
            let template = ((item + 0x34) as *const u32).read_unaligned();
            let label = ((item + 0x1C) as *const u32).read_unaligned();
            let mut words = [0u32; 8];
            for (w, word) in words.iter_mut().enumerate() {
                *word = ((item + 0x60 + w * 4) as *const u32).read_unaligned();
            }
            let rva = vt.wrapping_sub(base);
            match kinds.iter_mut().find(|(k, _, _)| *k == (rva, template)) {
                Some((_, n, samples)) => {
                    *n += 1;
                    if samples.len() < 6 {
                        samples.push((label, words));
                    }
                }
                None => kinds.push(((rva, template), 1, vec![(label, words)])),
            }
        }
        let mut text = format!(
            "tab {tab:#010x}: {used} used items of {capacity} (int vt rva {:#x}, toggle vt rva {:#x}, toggle template {:#010x})",
            meta.vt_int_main, meta.vt_toggle_main, meta.toggle_type_hash
        );
        for ((rva, template), n, samples) in &kinds {
            text.push_str(&format!("
  vt rva {rva:#x} template {template:#010x}: {n}"));
            for (label, words) in samples {
                let name = native_text(*label).unwrap_or_default();
                text.push_str(&format!("
    label {label:#010x} {name:?} +0x60.. {words:08x?}"));
            }
        }
        note(&text);
        kinds
            .iter()
            .filter(|((rva, template), _, _)| *rva == meta.vt_slider_main && *template == meta.slider_type_hash)
            .max_by_key(|(_, n, _)| *n)
            .map(|((_, template), _, _)| *template)
    }
}

unsafe fn pool_alloc_item(base: usize, meta: &DisplayMenu) -> Option<*mut u8> {
    // SAFETY: reads the title's global `CSettingsItem` pool pointer and
    // delegates to `pool_alloc_from_header` with its allocation tracker hook.
    unsafe {
        let pool = *((base + meta.item_pool) as *const usize);
        let reg_fn: PoolRegisterAllocFn = std::mem::transmute(base + meta.pool_register_alloc);
        pool_alloc_from_header(pool, Some(reg_fn))
    }
}

unsafe fn build_item(base: usize, meta: &DisplayMenu, spec: &ItemSpec) -> Option<*mut c_void> {
    let ptr = unsafe { pool_alloc_item(base, meta) }?;
    let addr = ptr as usize;

    // SAFETY: `ptr` is a freshly allocated, zeroed `CSettingsItem` pool slot.
    unsafe {
        ((addr + 0x08) as *mut usize).write(base + meta.vt_iface1);
        ((addr + 0x10) as *mut usize).write(base + meta.vt_iface2);
        ((addr + 0x1C) as *mut u32).write(spec.label_hash);
        ((addr + 0x20) as *mut u32).write(spec.desc_hash);
        ((addr + 0x2C) as *mut u32).write(spec.item_id);
        ((addr + 0x38) as *mut u8).write(0);
        ((addr + 0x39) as *mut u8).write(1);
        ((addr + 0x58) as *mut u32).write(spec.item_id);

        match spec.kind {
            WidgetKind::Toggle {
                off_idx,
                on_idx,
                default_on,
            } => {
                let cur = larp_hle::settings::get_setting_choice(spec.key);
                let is_on = u8::from(choice_to_toggle(cur, off_idx, on_idx, default_on));
                ((addr + 0x00) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_TOGGLE_MAIN_VT) as usize);
                ((addr + 0x34) as *mut u32).write(meta.toggle_type_hash);
                ((addr + 0x60) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_TOGGLE_INNER_VT) as usize);
                ((addr + 0x68) as *mut u8).write(is_on);
                ((addr + 0x69) as *mut u8).write(0);
                ((addr + 0x6A) as *mut u8).write(1);
                ((addr + 0x6B) as *mut u8).write(1);
                ((addr + 0x6C) as *mut u8).write(0);
                ((addr + 0x6D) as *mut u8).write(1);
            }
            WidgetKind::Binding => {
                ((addr + 0x00) as *mut usize).write(std::ptr::addr_of!(CUSTOM_BIND_MAIN_VT) as usize);
                // The reset row tries the title's button-like row (Control Scheme's),
                // which may draw no switch; the key rows keep the toggle's until it is
                // seen to work (`LARP_BIND_ROW_TEMPLATE` tries it on them too).
                let template = if spec.binding == Some(Binding::Reset) {
                    std::env::var("LARP_RESET_ROW_TEMPLATE")
                        .ok()
                        .and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok())
                        .unwrap_or(BUTTON_ROW_TEMPLATE)
                } else {
                    bind_row_template(meta.toggle_type_hash)
                };
                ((addr + 0x34) as *mut u32).write(template);
                ((addr + 0x60) as *mut usize).write(std::ptr::addr_of!(CUSTOM_BIND_INNER_VT) as usize);
                ((addr + 0x68) as *mut u8).write(0);
                ((addr + 0x69) as *mut u8).write(0);
                ((addr + 0x6A) as *mut u8).write(1);
                ((addr + 0x6B) as *mut u8).write(1);
                ((addr + 0x6C) as *mut u8).write(0);
                ((addr + 0x6D) as *mut u8).write(1);
            }
            WidgetKind::Slider { default } if drawn_as_slider(spec.kind) => {
                let max_v = spec.max_choice.max(1);
                let cur = slider_value(larp_hle::settings::get_setting_choice(spec.key), default, max_v);
                spec.last_label_state.store(cur as u64, Ordering::Release);
                ((addr + 0x00) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_SLIDER_MAIN_VT) as usize);
                ((addr + 0x34) as *mut u32).write(slider_type());
                ((addr + 0x60) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_SLIDER_INNER_VT) as usize);
                ((addr + 0x68) as *mut i32).write(cur);
                ((addr + 0x6C) as *mut i32).write(1);
                ((addr + 0x70) as *mut i32).write(max_v);
                ((addr + 0x74) as *mut i32).write(1);
                ((addr + 0x78) as *mut i32).write(cur - 1);
                ((addr + 0x7C) as *mut i32).write(max_v - 1);
            }
            WidgetKind::Stepper | WidgetKind::Slider { .. } => {
                let max_v = larp_hle::settings::setting_choice_count(spec.key)
                    .map(|c| (c.saturating_sub(1)) as i32)
                    .unwrap_or(spec.max_choice)
                    .max(1);
                let cur = larp_hle::settings::get_setting_choice(spec.key)
                    .unwrap_or(0)
                    .min(max_v as usize) as i32;
                spec.last_label_state.store(cur as u64, Ordering::Release);
                ((addr + 0x00) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_INT_MAIN_VT) as usize);
                ((addr + 0x34) as *mut u32).write(0);
                ((addr + 0x60) as *mut usize)
                    .write(std::ptr::addr_of!(CUSTOM_INT_INNER_VT) as usize);
                ((addr + 0x68) as *mut i32).write(cur);
                ((addr + 0x6C) as *mut i32).write(0);
                ((addr + 0x70) as *mut i32).write(max_v);
                ((addr + 0x74) as *mut i32).write(1);
                ((addr + 0x78) as *mut i32).write(cur);
                ((addr + 0x7C) as *mut i32).write(max_v);
            }
        }
    }
    Some(ptr as *mut c_void)
}

/// Ensures `group` has a valid backing array with room for at least one more
/// item, growing it if needed. Called *before* allocating from the title's
/// `CSettingsItem` pool so a refused/failed grow never leaks a pool slot.
unsafe fn reserve_group_slot(base: usize, meta: &DisplayMenu, group: *mut c_void) -> bool {
    // SAFETY: `group` is a valid `CSettingsGroup` returned by `FindOrCreateGroup`.
    unsafe {
        let g = group as usize;
        let cap = (g as *const u32).read_unaligned();
        let count = ((g + 4) as *const u32).read_unaligned();
        if count >= cap {
            let grow = if count >= 2 { count / 2 } else { 1 };
            let grow_fn: GrowItemArrayFn = std::mem::transmute(base + meta.grow_item_array);
            grow_fn(group, count + grow);
        }
        let cap = (g as *const u32).read_unaligned();
        let count = ((g + 4) as *const u32).read_unaligned();
        let items_arr = ((g + 8) as *const usize).read_unaligned();
        count < cap && items_arr != 0
    }
}

#[cfg(test)]
unsafe fn append_item_to_group(
    base: usize,
    meta: &DisplayMenu,
    group: *mut c_void,
    item: *mut c_void,
) -> bool {
    // SAFETY: `group` is a valid `CSettingsGroup` returned by `FindOrCreateGroup`.
    unsafe {
        if !reserve_group_slot(base, meta, group) {
            return false;
        }
        let g = group as usize;
        let cap = (g as *const u32).read_unaligned();
        let count = ((g + 4) as *const u32).read_unaligned();
        let items_arr = ((g + 8) as *const usize).read_unaligned();
        if count >= cap || items_arr == 0 {
            return false;
        }
        ((items_arr + (count as usize) * 8) as *mut *mut c_void).write_unaligned(item);
        ((g + 4) as *mut u32).write_unaligned(count + 1);
        true
    }
}

/// Reserves a slot in `group` before invoking `build` so a failed/refused
/// group grow never consumes a slot from the title's `CSettingsItem` pool.
unsafe fn try_append_built_item(
    base: usize,
    meta: &DisplayMenu,
    group: *mut c_void,
    build: impl FnOnce() -> Option<*mut c_void>,
) -> bool {
    // SAFETY: `group` is a valid `CSettingsGroup`; `reserve_group_slot` verifies
    // capacity and array pointer before `build` allocates any pool slot.
    unsafe {
        if !reserve_group_slot(base, meta, group) {
            return false;
        }
        let Some(item) = build() else {
            return false;
        };
        let g = group as usize;
        let cap = (g as *const u32).read_unaligned();
        let count = ((g + 4) as *const u32).read_unaligned();
        let items_arr = ((g + 8) as *const usize).read_unaligned();
        if count >= cap || items_arr == 0 {
            return false;
        }
        ((items_arr + (count as usize) * 8) as *mut *mut c_void).write_unaligned(item);
        ((g + 4) as *mut u32).write_unaligned(count + 1);
        true
    }
}

unsafe extern "C" fn hook_load_category(list: *mut c_void, tab_id: *const u32) {
    let orig = ORIG_LOAD_CATEGORY.load(Ordering::Acquire);
    if orig != 0 {
        // SAFETY: trampoline produced by `larp_loader::detour` for this exact signature.
        let f: LoadCategoryFn = unsafe { std::mem::transmute(orig) };
        unsafe { f(list, tab_id) };
    }
    if list.is_null() || tab_id.is_null() {
        return;
    }
    let Some(st) = STATE.get() else { return };
    // SAFETY: `tab_id` is non-null, passed by the title's `LoadCategory` caller.
    let tid = unsafe { tab_id.read_unaligned() };
    {
        let mut seen = TABS_SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if !seen.contains(&tid) && seen.len() < 64 {
            seen.push(tid);
            tracing::info!("display_menu: tab {tid:#010x} opened (LARP_MNK_MENU_TAB={tid:#010x} puts mouse and keyboard there)");
        }
    }

    // SAFETY: we are on the UI thread immediately after the title finished
    // populating `list` for this tab.
    unsafe {
        init_custom_vtables(st.base, &st.meta);
        let first_visit = {
            let mut dumped = DUMPED.lock().unwrap_or_else(|e| e.into_inner());
            let first = !dumped.contains(&tid) && dumped.len() < 16;
            if first {
                dumped.push(tid);
            }
            first
        };
        if first_visit {
            if let Some(t) = find_slider_type(st.base, &st.meta, tid) {
                if slider_type() == 0 {
                    SLIDER_TYPE.store(t, Ordering::Relaxed);
                    note(&format!("sliders: template {t:#010x}"));
                }
            }
        }
        let find_or_create: FindOrCreateGroupFn =
            std::mem::transmute(st.base + st.meta.find_or_create_group);
        let mut added = 0u32;
        for (gi, group) in st.groups.iter().enumerate() {
            if group_tab(group.tab, &st.meta, st.mnk_tab) != tid {
                continue;
            }
            let desc = [group.hash, 0u32];
            let grp = find_or_create(list, &desc);
            if grp.is_null() {
                tracing::warn!("display_menu: the title gave no group for {} in tab {tid:#010x}", GROUPS[gi].title);
                continue;
            }
            // Guard against duplicate injection if `LoadCategory` is ever re-entered
            // on a group that already holds items.
            if ((grp as usize + 4) as *const u32).read_unaligned() != 0 {
                tracing::debug!("display_menu: group {gi} already filled in tab {tid:#010x}");
                continue;
            }
            for spec in st.items.iter().filter(|it| it.group == gi) {
                if try_append_built_item(st.base, &st.meta, grp, || {
                    build_item(st.base, &st.meta, spec)
                }) {
                    added += 1;
                }
            }
        }
        if added > 0 {
            tracing::info!("display_menu: {added} larp rows added to tab {tid:#010x}");
            note(&format!("tab {tid:#010x}: {added} larp rows added"));
            note(&larp_hle::menupointer::status());
            let count_fn: CountVisibleRowsFn =
                std::mem::transmute(st.base + st.meta.count_visible_rows);
            let set_rows_fn: SetRowCountFn = std::mem::transmute(st.base + st.meta.set_row_count);
            let set_obs_fn: SetObservableCountFn =
                std::mem::transmute(st.base + st.meta.set_observable_count);
            let mut vis_items = 0u32;
            let total_rows = count_fn(list, &mut vis_items);
            let adj_rows = if total_rows >= 2 {
                total_rows - 1
            } else {
                total_rows
            };
            set_rows_fn(list, adj_rows);
            set_obs_fn((list as usize + 0x228) as *mut c_void, vis_items, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static LOCALE_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn every_display_entry_exists_in_settings_catalog() {
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = larp_core::i18n::language();
        larp_core::i18n::set_language(Some("en"));
        let (texts, groups, items) = build_catalog();
        larp_core::i18n::set_language(Some(prev));
        let settings_rows = items.iter().filter(|it| it.binding.is_none()).count();
        assert_eq!(settings_rows, GROUPS.iter().map(|g| g.entries.len()).sum::<usize>());
        assert_eq!(groups.len(), GROUPS.len() + BINDING_GROUPS.len());
        // Every rebindable key has a row, and there is one reset row.
        let bindings = items.iter().filter(|it| matches!(it.binding, Some(Binding::Action(_)))).count();
        assert_eq!(bindings, larp_hle::modules::gameinput::mnk::binding_rows().len());
        assert_eq!(items.iter().filter(|it| it.binding == Some(Binding::Reset)).count(), 1);
        for g in &groups {
            assert!(texts.contains_key(&g.hash));
        }
        for item in &items {
            let label = texts.get(&item.label_hash).expect("label registered");
            let desc = texts.get(&item.desc_hash).expect("desc registered");
            assert!(!label.as_bytes().is_empty(), "empty label for {}", item.key);
            assert!(!desc.as_bytes().is_empty(), "empty desc for {}", item.key);
            if matches!(item.kind, WidgetKind::Stepper) {
                let s = desc.to_str().unwrap();
                assert!(s.starts_with("1=default,"), "missing choice legend for {}: {s}", item.key);
                assert!(item.value_labels.len() >= 2, "missing value labels for {}", item.key);
                assert!(
                    item.value_labels[0].to_str().unwrap().ends_with(": Default"),
                    "unexpected default value label for {}",
                    item.key
                );
            }
        }
    }

    #[test]
    fn mouse_and_keyboard_group_follows_its_tab_variable() {
        let meta = larp_game::hooks::hooks("b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93")
            .and_then(|h| h.display_menu)
            .expect("1.0.2.1 has the menu");
        assert_eq!(mnk_tab_from_env(None), None);
        assert_eq!(mnk_tab_from_env(Some("0x1234_ABCD")), Some(0x1234_ABCD));
        assert_eq!(mnk_tab_from_env(Some(" 4660 ")), Some(4660));
        assert_eq!(mnk_tab_from_env(Some("0")), None);
        assert_eq!(mnk_tab_from_env(Some("controls")), None);
        // Unset: mouse and keyboard in the Controller tab; set: it moves, Display stays.
        assert_eq!(group_tab(Tab::MouseAndKeyboard, &meta, None), meta.controller_tab_id);
        assert_eq!(group_tab(Tab::MouseAndKeyboard, &meta, Some(0x1234_ABCD)), 0x1234_ABCD);
        assert_eq!(group_tab(Tab::Display, &meta, Some(0x1234_ABCD)), meta.display_tab_id);
    }

    #[test]
    fn binding_rows_name_their_key_and_sit_in_their_context_group() {
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (texts, groups, items) = build_catalog();
        let title = |g: usize| texts.get(&groups[g].hash).unwrap().to_str().unwrap().to_owned();
        let jump = items.iter().find(|it| it.binding_label == "Jump / climb").expect("jump row");
        assert_eq!(title(jump.group), "KEYS: ON FOOT");
        let text = lookup_synthetic_text(&texts, &items, jump.label_hash, |_| None).unwrap();
        assert_eq!(unsafe { std::ffi::CStr::from_ptr(text) }.to_str().unwrap(), "Jump / climb: Space");
        let horn = items.iter().find(|it| it.binding_label == "Horn").expect("horn row");
        assert_eq!(title(horn.group), "KEYS: DRIVING");
        let tab = items.iter().find(|it| it.binding_label == "Next tab").expect("next tab row");
        assert_eq!(title(tab.group), "KEYS: MENUS");
        // Groups keep their rows together, in order.
        let order: Vec<usize> = items.iter().map(|it| it.group).collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
    }

    #[test]
    fn a_slider_stands_at_its_choice_or_its_default() {
        assert_eq!(slider_value(None, 10, 20), 10);
        assert_eq!(slider_value(Some(0), 10, 20), 10);
        assert_eq!(slider_value(Some(1), 10, 20), 1);
        assert_eq!(slider_value(Some(20), 10, 20), 20);
        assert_eq!(slider_value(Some(99), 10, 20), 20);
    }

    #[test]
    fn mouse_and_keyboard_rows_are_their_own_group() {
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (_texts, _groups, items) = build_catalog();
        let mnk = GROUPS.iter().position(|g| g.tab == Tab::MouseAndKeyboard).unwrap();
        let keys: Vec<_> = items.iter().filter(|it| it.group == mnk).map(|it| it.key).collect();
        assert_eq!(
            keys,
            ["darner_mouse", "mnk_layout", "mouse_camera", "mouse_sensitivity", "mouse_invert_y", "mnk_focus_single", "wheel_sensitivity"]
        );
        let sens = items.iter().find(|it| it.key == "mouse_sensitivity").unwrap();
        // Default plus the twenty levels.
        assert_eq!(sens.value_labels.len(), 21);
        assert!(matches!(sens.kind, WidgetKind::Slider { default: 10 }));
        assert!(items.iter().filter(|it| it.group != mnk).all(|it| !keys.contains(&it.key)));
    }

    #[test]
    fn toggle_choice_mapping_respects_default_and_explicit_indices() {
        assert!(choice_to_toggle(None, 1, 2, true));
        assert!(!choice_to_toggle(None, 1, 2, false));
        assert!(choice_to_toggle(Some(0), 1, 2, true));
        assert!(!choice_to_toggle(Some(1), 1, 2, true));
        assert!(choice_to_toggle(Some(2), 1, 2, false));
    }

    #[test]
    fn unknown_build_has_no_display_menu_hooks() {
        assert!(
            larp_game::hooks::hooks("0000000000000000000000000000000000000000000000000000000000000000")
                .is_none()
        );
    }

    #[test]
    fn known_build_display_menu_signatures_are_valid_detour_lengths() {
        let build = larp_game::KNOWN_BUILDS[0].blake3;
        let dm = larp_game::hooks::hooks(build)
            .and_then(|h| h.display_menu)
            .expect("known build has display_menu");
        assert!((5..=19).contains(&dm.load_category.entry.len()));
        assert!((5..=19).contains(&dm.text_lookup.entry.len()));
        assert_ne!(dm.display_tab_id, 0);
        assert_ne!(dm.item_pool, 0);
    }

    #[test]
    fn build_catalog_assigns_unique_synthetic_hashes_without_collisions() {
        use std::collections::HashSet;
        let (texts, groups, items) = build_catalog();
        let mut seen_text_hashes = HashSet::new();
        let mut seen_item_ids = HashSet::new();

        for g in &groups {
            assert!(seen_text_hashes.insert(g.hash));
        }
        for item in &items {
            assert!((SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&item.label_hash));
            assert!((SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&item.alt_label_hash));
            assert!((SYNTH_HASH_BASE..SYNTH_HASH_END).contains(&item.desc_hash));
            assert!(item.item_id >= SYNTH_HASH_BASE);
            assert!(
                seen_text_hashes.insert(item.label_hash),
                "duplicate label_hash for {}",
                item.key
            );
            assert!(
                seen_text_hashes.insert(item.alt_label_hash),
                "duplicate alt_label_hash for {}",
                item.key
            );
            // The binding rows share one description.
            assert!(
                seen_text_hashes.insert(item.desc_hash) || item.binding.is_some(),
                "duplicate desc_hash for {}",
                item.key
            );
            assert!(
                seen_item_ids.insert(item.item_id),
                "duplicate item_id for {}",
                item.key
            );
        }
        assert_eq!(texts.len(), seen_text_hashes.len());
    }

    #[test]
    fn text_lookup_resolves_synthetic_hashes_and_falls_back_for_native_or_unknown() {
        use std::ffi::CStr;
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = larp_core::i18n::language();
        larp_core::i18n::set_language(Some("en"));
        let (texts, groups, items) = build_catalog();
        larp_core::i18n::set_language(Some(prev));

        // Native GXT2 hashes (< SYNTH_HASH_BASE) must fall back (None).
        assert!(lookup_synthetic_text(&texts, &items, 0x0000_0000, |_| None).is_none());
        assert!(lookup_synthetic_text(&texts, &items, 0x8CB1_18F1, |_| None).is_none());
        // Unknown synthetic hashes must also fall back (None).
        assert!(lookup_synthetic_text(&texts, &items, SYNTH_HASH_BASE + 0xFFFF, |_| None).is_none());

        // Group headers resolve to their titles.
        for (g, built) in GROUPS.iter().zip(&groups) {
            let grp = lookup_synthetic_text(&texts, &items, built.hash, |_| None)
                .expect("group hash resolves");
            assert_eq!(unsafe { CStr::from_ptr(grp) }.to_str().unwrap(), g.title);
        }

        // Stepper label dynamically reflects active choice index (0 = Default, 3 = 60).
        let fps = items.iter().find(|it| it.key == "frame_rate").expect("frame_rate item");
        let fps_def = lookup_synthetic_text(&texts, &items, fps.label_hash, |_| Some(0))
            .expect("fps default label");
        assert_eq!(
            unsafe { CStr::from_ptr(fps_def) }.to_str().unwrap(),
            "Frame-rate cap: Default"
        );
        let fps_60 = lookup_synthetic_text(&texts, &items, fps.label_hash, |_| Some(3))
            .expect("fps 60 label");
        assert_eq!(
            unsafe { CStr::from_ptr(fps_60) }.to_str().unwrap(),
            "Frame-rate cap: 60"
        );
    }

    #[test]
    fn install_refuses_cleanly_on_unknown_build_without_touching_memory() {
        // Passing base = 0 would segfault if `install` tried to read or patch memory.
        install(
            "0000000000000000000000000000000000000000000000000000000000000000",
            0,
        );
        assert!(STATE.get().is_none());
        assert_eq!(ORIG_LOAD_CATEGORY.load(Ordering::Acquire), 0);
        assert_eq!(ORIG_TEXT_LOOKUP.load(Ordering::Acquire), 0);
    }

    #[test]
    fn pool_header_validation_rejects_invalid_and_preserves_state() {
        #[repr(C)]
        struct FakePool {
            storage: usize,
            elem_size: u32,
            capacity: u32,
            count: u32,
            _pad0: u32,
            tracker: usize,
            free_head: usize,
            next_arr: usize,
            used_flag: u32,
            _pad1: u32,
        }

        let mut storage = [0xAAu8; 0x100 * 2];
        let mut next_arr = [1u32, POOL_EMPTY_HEAD];

        // 1. Null storage must be rejected BEFORE mutating free_head or count.
        let mut null_storage = FakePool {
            storage: 0,
            elem_size: 0x100,
            capacity: 2,
            count: 0,
            _pad0: 0,
            tracker: 0,
            free_head: 0,
            next_arr: next_arr.as_mut_ptr() as usize,
            used_flag: 0x8000_0000,
            _pad1: 0,
        };
        assert!(unsafe { pool_alloc_from_header((&raw mut null_storage) as usize, None) }.is_none());
        assert_eq!(null_storage.free_head, 0);
        assert_eq!(null_storage.count, 0);

        // 2. Undersized elem_size (< 0x80) must be rejected BEFORE mutating pool.
        let mut undersized = FakePool {
            storage: storage.as_mut_ptr() as usize,
            elem_size: 0x7C,
            capacity: 2,
            count: 0,
            _pad0: 0,
            tracker: 0,
            free_head: 0,
            next_arr: next_arr.as_mut_ptr() as usize,
            used_flag: 0x8000_0000,
            _pad1: 0,
        };
        assert!(unsafe { pool_alloc_from_header((&raw mut undersized) as usize, None) }.is_none());
        assert_eq!(undersized.free_head, 0);
        assert_eq!(undersized.count, 0);

        // 3. Out-of-bounds free_head (>= capacity) must be rejected without mutation.
        let mut oob_head = FakePool {
            storage: storage.as_mut_ptr() as usize,
            elem_size: 0x100,
            capacity: 2,
            count: 0,
            _pad0: 0,
            tracker: 0,
            free_head: 2,
            next_arr: next_arr.as_mut_ptr() as usize,
            used_flag: 0x8000_0000,
            _pad1: 0,
        };
        assert!(unsafe { pool_alloc_from_header((&raw mut oob_head) as usize, None) }.is_none());
        assert_eq!(oob_head.free_head, 2);
        assert_eq!(oob_head.count, 0);

        // 4. Valid pool allocates slot 0, zeroes it, advances free_head to 1, and increments count.
        let mut valid = FakePool {
            storage: storage.as_mut_ptr() as usize,
            elem_size: 0x100,
            capacity: 2,
            count: 0,
            _pad0: 0,
            tracker: 0,
            free_head: 0,
            next_arr: next_arr.as_mut_ptr() as usize,
            used_flag: 0x8000_0000,
            _pad1: 0,
        };
        let ptr = unsafe { pool_alloc_from_header((&raw mut valid) as usize, None) }
            .expect("valid pool allocates slot 0");
        assert_eq!(ptr as usize, storage.as_ptr() as usize);
        assert_eq!(valid.free_head, 1);
        assert_eq!(valid.count, 1);
        assert!(storage[..0x100].iter().all(|&b| b == 0));
    }

    #[test]
    fn build_catalog_respects_active_i18n_locale() {
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = larp_core::i18n::language();
        larp_core::i18n::set_language(Some("de"));
        let (texts, _groups, items) = build_catalog();
        larp_core::i18n::set_language(Some(prev));

        let fps = items.iter().find(|it| it.key == "frame_rate").expect("frame_rate");
        assert_eq!(
            texts.get(&fps.label_hash).and_then(|c| c.to_str().ok()),
            Some("FPS-Limit")
        );
        assert_eq!(
            fps.value_labels[0].to_str().ok(),
            Some("FPS-Limit: Standard")
        );
    }

    #[test]
    fn native_hash_above_synth_range_is_forwarded_to_original() {
        use std::ffi::CStr;
        let _guard = LOCALE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (texts, _groups, items) = build_catalog();
        let native_sentinel = CString::new("NATIVE_GXT2_STRING").unwrap();

        // Native hashes at or above SYNTH_HASH_END (and unallocated hashes in-range)
        // must be forwarded directly to the original lookup callback.
        for &hash in &[SYNTH_HASH_END, 0xC0DE_BEEF, 0xFFFF_FFFF, SYNTH_HASH_END - 1] {
            let mut forwarded = false;
            let ptr = dispatch_text_lookup(
                &texts,
                &items,
                hash,
                |_| None,
                || {
                    forwarded = true;
                    native_sentinel.as_ptr()
                },
            );
            assert!(forwarded, "expected hash 0x{hash:08X} to forward to original lookup");
            assert_eq!(
                unsafe { CStr::from_ptr(ptr) }.to_str().unwrap(),
                "NATIVE_GXT2_STRING"
            );
        }
    }

    #[repr(C)]
    struct FakeGroup {
        cap: u32,
        count: u32,
        items_arr: usize,
    }

    fn meta_with_grow(grow_fn: GrowItemArrayFn) -> DisplayMenu {
        let build = larp_game::KNOWN_BUILDS[0].blake3;
        let mut dm = larp_game::hooks::hooks(build)
            .and_then(|h| h.display_menu)
            .expect("known build has display_menu");
        dm.grow_item_array = grow_fn as usize;
        dm
    }

    unsafe extern "C" fn grow_refused(_group: *mut c_void, _new_cap: u32) {}

    unsafe extern "C" fn grow_expand_by_one(group: *mut c_void, new_cap: u32) {
        let g = unsafe { &mut *(group as *mut FakeGroup) };
        if new_cap > g.cap && g.items_arr != 0 {
            g.cap = new_cap.min(3);
        }
    }

    #[test]
    fn append_after_a_grow_writes_inside_the_array_and_counts_once() {
        let sentinel = 0xDEAD_BEEFusize as *mut c_void;
        let mut backing = [std::ptr::null_mut(), std::ptr::null_mut(), sentinel, sentinel];
        let mut group = FakeGroup {
            cap: 2,
            count: 2,
            items_arr: backing.as_mut_ptr() as usize,
        };
        let meta = meta_with_grow(grow_expand_by_one);
        let item = 0x1234_5678usize as *mut c_void;
        let ok = unsafe {
            append_item_to_group(0, &meta, (&raw mut group) as *mut c_void, item)
        };
        assert!(ok);
        assert_eq!((group.cap, group.count), (3, 3));
        assert_eq!(backing[2], item);
        assert_eq!(backing[3], sentinel);
    }

    #[test]
    fn append_adds_nothing_when_the_grow_leaves_no_room() {
        let sentinel = 0xDEAD_BEEFusize as *mut c_void;
        let mut backing = [std::ptr::null_mut(), std::ptr::null_mut(), sentinel];
        let mut group = FakeGroup {
            cap: 2,
            count: 2,
            items_arr: backing.as_mut_ptr() as usize,
        };
        let meta = meta_with_grow(grow_refused);
        let item = 0x1234_5678usize as *mut c_void;
        let ok = unsafe {
            append_item_to_group(0, &meta, (&raw mut group) as *mut c_void, item)
        };
        assert!(!ok);
        assert_eq!((group.cap, group.count), (2, 2));
        assert_eq!(backing[2], sentinel);
    }

    #[test]
    fn append_adds_nothing_to_a_group_without_an_array() {
        let mut group = FakeGroup {
            cap: 0,
            count: 0,
            items_arr: 0,
        };
        let meta = meta_with_grow(grow_refused);
        let item = 0x1234_5678usize as *mut c_void;
        let ok = unsafe {
            append_item_to_group(0, &meta, (&raw mut group) as *mut c_void, item)
        };
        assert!(!ok);
        assert_eq!(group.count, 0);
    }

    #[test]
    fn refused_group_grow_does_not_consume_pool_slot() {
        #[repr(C)]
        struct FakePool {
            storage: usize,
            elem_size: u32,
            capacity: u32,
            count: u32,
            _pad0: u32,
            tracker: usize,
            free_head: usize,
            next_arr: usize,
            used_flag: u32,
            _pad1: u32,
        }

        let mut storage = [0xAAu8; 0x100 * 2];
        let mut next_arr = [1u32, POOL_EMPTY_HEAD];
        let mut pool = FakePool {
            storage: storage.as_mut_ptr() as usize,
            elem_size: 0x100,
            capacity: 2,
            count: 0,
            _pad0: 0,
            tracker: 0,
            free_head: 0,
            next_arr: next_arr.as_mut_ptr() as usize,
            used_flag: 0x8000_0000,
            _pad1: 0,
        };

        let sentinel = 0xDEAD_BEEFusize as *mut c_void;
        let mut backing = [std::ptr::null_mut(), std::ptr::null_mut(), sentinel, sentinel];
        let mut group = FakeGroup {
            cap: 2,
            count: 2,
            items_arr: backing.as_mut_ptr() as usize,
        };

        // 1. When grow is refused, try_append_built_item returns false and MUST NOT
        //    consume any slot from the pool (free_head and count stay untouched).
        let meta_refused = meta_with_grow(grow_refused);
        let ok = unsafe {
            try_append_built_item(0, &meta_refused, (&raw mut group) as *mut c_void, || {
                pool_alloc_from_header((&raw mut pool) as usize, None).map(|p| p as *mut c_void)
            })
        };
        assert!(!ok);
        assert_eq!((group.cap, group.count), (2, 2));
        assert_eq!(backing[2], sentinel);
        assert_eq!(pool.free_head, 0);
        assert_eq!(pool.count, 0);

        // 2. When grow succeeds, one pool slot is allocated and appended inside bounds.
        let meta_ok = meta_with_grow(grow_expand_by_one);
        let ok2 = unsafe {
            try_append_built_item(0, &meta_ok, (&raw mut group) as *mut c_void, || {
                pool_alloc_from_header((&raw mut pool) as usize, None).map(|p| p as *mut c_void)
            })
        };
        assert!(ok2);
        assert_eq!((group.cap, group.count), (3, 3));
        assert_eq!(backing[2], storage.as_mut_ptr() as *mut c_void);
        assert_eq!(backing[3], sentinel);
        assert_eq!(pool.free_head, 1);
        assert_eq!(pool.count, 1);
    }
}
