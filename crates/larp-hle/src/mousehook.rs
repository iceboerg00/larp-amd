//! Native 1:1 mouse camera for the title (build 1.0.2.1; RVAs from the
//! preferred base `0x140000000`), on with mouse and keyboard (`LARP_MNK=1`;
//! `LARP_NATIVE_MOUSE=0` leaves the camera to the pad).
//!
//! Ported from Darner (`crates/darner-hle/src/mousehook.rs`, GPL-3.0,
//! TrustNo1, git.gtahub.st/trustno1/Darner, release v2026.12.04.01): the look
//! hook, the pause/menu checks, the radial wheel check and the vehicle seat.
//! Map, menu and stick additions from VGLALALA/vodka-rdna v1.2.1 (GPL-3.0).
//! Hooks `look_pull` (`0x140e4e3d0`), the one consumer that fills the
//! `LookInputBlock` `(dHeading, dPitch)` radian deltas for both of the
//! title's look cameras. When it returns, the raw mouse motion since the last
//! call, times the sensitivity and the title's own zoom scale (`[block +
//! 0x30]`, `[block + 0x34]`), is added to the deltas `[block + 0x00]`
//! (heading) and `[block + 0x04]` (pitch). Every read of the title's data
//! waits for the hook's prologue to match that build's bytes.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use larp_loader::callhook::{self, Regs};

use crate::modules::gameinput::mnk;

const PREFERRED: usize = 0x1_4000_0000;
const LOOK_PULL: usize = 0x00e4_e3d0;
const LOOK_PULL_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];

const ENGINE_TIME_MS: usize = 0x0abb_ef40;
const UI_FRONTEND_ACTIVE: usize = 0x0984_8c01;
const USER_PAUSE: usize = 0x0abb_e2e0;
const MENU_PAUSE: usize = 0x0abb_e2e1;
const SYS_PAUSE: usize = 0x0744_6278;
const EXTRA_PAUSE: usize = 0x0745_3ed0;
const UI_MODAL_MGR: usize = 0x09e2_4df8;
const LOCAL_PLAYER: usize = 0x0ab5_6e38;
const UI_HUD_MGR: usize = 0x0999_abd8;
const HUD_STD_STATE_VFN: usize = 0x04df_8430;

const ENTITY_TYPE_VEHICLE: u8 = 2;
const ENTITY_TYPE_PED: u8 = 3;
const INVALID_HANDLE_IDX: u32 = 0x0001_ffff;
const MODEL_TYPE_MASK: u8 = 0x07;
const MODEL_TYPE_VEHICLE: u8 = 5;
const VEH_MODEL_TYPE_OFF: u64 = 0x1dc;
const VEH_TYPE_AIRCRAFT_MASK: u32 = 0x62;
const PED_COMP_STRIDE: usize = 0x0abb_eecc;
const PED_COMP_MAP: usize = 0x0abb_eed8;
const PED_COMP_POOLS: usize = 0x0abb_eee8;
const PED_COMP_VEH_ALT: usize = 0x46;
const PED_COMP_VEHICLE: usize = 0x47;
const PED_IN_VEHICLE_BIT: u32 = 0x20;
const PED_POOL: usize = 0x0abb_6918;
const ENTITY_POOL_PED: usize = 0x0abb_e7d8;
const GLOBAL_COMP_REGISTRY: usize = 0x0abb_f3b0;
const GLOBAL_COMP_REG_STRIDE: usize = 0x238;
const VEH_SEAT_COMP_SLOT_OFF: usize = 0x77;

const HUD_QUICK_SELECT: u32 = 0x2c79_0e9c; // joaat("hud_quick_select"): weapon / equipment / radio wheel
const HUD_PAUSE_MENU: u32 = 0x01c4_6ad2; // joaat("pause_menu")
const HUD_SHOP_MENU: u32 = 0x4ce0_2008; // joaat("shop_menu")

/// The image, once the look hook is in (0: not hooked).
static BASE: AtomicUsize = AtomicUsize::new(0);
/// The image, once its bytes are known to be build 1.0.2.1 (for the read-only checks).
static READ_BASE: AtomicUsize = AtomicUsize::new(0);
static AFTER: AtomicUsize = AtomicUsize::new(0);
static LAST_LOGGED_SEAT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Calls of `look_pull` under way on this thread: `(real_ret, block)`.
    static LOOK_CALLS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

/// The player's vehicle seat, from the title's entity state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VehicleSeat {
    #[default]
    None,
    Driver,
    AircraftPilot,
    Passenger,
}

fn ptr_ok(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

fn ptr_ok_u16(at: u64) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 1) == 0
}

/// The mapped image's size, from its headers.
fn image_size(base: usize) -> usize {
    // SAFETY: a mapped image keeps its headers: `e_lfanew` at 0x3c, and the
    // 64-bit optional header's `SizeOfImage` at NT headers + 0x50.
    unsafe {
        let nt = base + ((base + 0x3c) as *const u32).read_unaligned() as usize;
        ((nt + 0x50) as *const u32).read_unaligned() as usize
    }
}

fn bytes(base: usize, rva: usize, n: usize) -> Vec<u8> {
    if rva.saturating_add(n) > image_size(base) {
        return Vec::new();
    }
    // SAFETY: inside the mapped image, whose headers gave its size.
    unsafe { std::slice::from_raw_parts((base + rva) as *const u8, n) }.to_vec()
}

unsafe extern "C" fn look_entered(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved volatile registers and stack return slot.
    let regs = unsafe { &mut *regs };
    let block = regs.rcx;
    if !ptr_ok(block) {
        return;
    }
    LOOK_CALLS.with(|c| c.borrow_mut().push((regs.ret, block)));
    regs.ret = AFTER.load(Ordering::Relaxed) as u64;
}

unsafe extern "C" fn look_returned(_rax: u64, slot: *mut u64) {
    let Some((ret, block)) = LOOK_CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    // SAFETY: `after_code`'s return-address slot on the stack.
    unsafe { *slot = ret };

    if !mnk::native_mouse_enabled() || is_radial_wheel_active() {
        return;
    }
    if MENUS_ON.load(Ordering::Acquire) && mnk::mouse_captured() {
        // Check if GTA VI's own `look_pull` disabled camera look on this block:
        // `0x140a050a6` zeroes heading/pitch when `[block + 0x34c] == 0`, and
        // `0x140e4e51a`/`0x140e4e52c` multiply heading/pitch by `[block + 0x20..+0x28]`
        // and `[block + 0x30..+0x38]`. When disabled, never inject 1:1 mouse deltas
        // and signal `camera_locked_for_minigame()` so mouse routes to the right stick.
        let block_locked = unsafe {
            let count = (block as *const u8)
                .add(0x34c)
                .cast::<u32>()
                .read_unaligned();
            let s20 = (block as *const u8)
                .add(0x20)
                .cast::<f32>()
                .read_unaligned();
            let s24 = (block as *const u8)
                .add(0x24)
                .cast::<f32>()
                .read_unaligned();
            let s30 = (block as *const u8)
                .add(0x30)
                .cast::<f32>()
                .read_unaligned();
            let s34 = (block as *const u8)
                .add(0x34)
                .cast::<f32>()
                .read_unaligned();
            count == 0 || (s20 == 0.0 && s24 == 0.0) || (s30 == 0.0 && s34 == 0.0)
        };
        LAST_LOOK_US.store(now_us().max(1), Ordering::Relaxed);
        LOOK_LOCKED_BY_BLOCK.store(block_locked, Ordering::Relaxed);
        if block_locked || mnk::stick_routed() || minigame::active() {
            return;
        }
    }
    let (dx, dy) = mnk::take_mouse_delta_for_block(block as usize);
    if dx == 0 && dy == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        let base = BASE.load(Ordering::Relaxed);
        let sens = mnk::mouse_sensitivity();
        let invert_y = mnk::mouse_invert_y();
        // SAFETY: `block` is the live `LookInputBlock` whose callee just
        // filled `+0x00..+0x38`; `base + ENGINE_TIME_MS` lies inside mapped `.data`.
        unsafe {
            let zoom_x = (block as *const u8)
                .add(0x30)
                .cast::<f32>()
                .read_unaligned();
            let zoom_y = (block as *const u8)
                .add(0x34)
                .cast::<f32>()
                .read_unaligned();
            let sx = if zoom_x.is_finite() && (0.02..=2.0).contains(&zoom_x) {
                zoom_x
            } else {
                1.0
            };
            let sy = if zoom_y.is_finite() && (0.02..=2.0).contains(&zoom_y) {
                zoom_y
            } else {
                1.0
            };
            // Z up, right handed: the mouse right (+dx) turns clockwise
            // (-heading), the mouse up (-dy) raises the pitch.
            let dh = -(dx as f32) * sens * sx;
            let dp = if invert_y { dy as f32 } else { -(dy as f32) } * sens * sy;
            let heading_ptr = (block as *mut u8).cast::<f32>();
            let pitch_ptr = (block as *mut u8).add(0x04).cast::<f32>();
            let cur_h = heading_ptr.read_unaligned();
            let cur_p = pitch_ptr.read_unaligned();
            heading_ptr.write_unaligned(if cur_h.is_finite() { cur_h + dh } else { dh });
            pitch_ptr.write_unaligned(if cur_p.is_finite() { cur_p + dp } else { dp });
            // The block's "looked lately" fields, as a stick that moved.
            let now_ms = ((base + ENGINE_TIME_MS) as *const u32).read_unaligned();
            (block as *mut u8)
                .add(0x8c)
                .cast::<f32>()
                .write_unaligned(1.0);
            (block as *mut u8)
                .add(0x90)
                .cast::<u32>()
                .write_unaligned(now_ms);
            (block as *mut u8).add(0x94).write(1);
        }
    });
}

/// Whether the HUD component `hash` is shown, from the HUD manager's sorted
/// table (`count` entries at `entries`).
unsafe fn hud_comp_visible(base: usize, entries: u64, count: usize, hash: u32) -> bool {
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let entry = entries + (mid * 16) as u64;
        // SAFETY: the caller checked `entries` points at a table of `count` entries.
        let entry_hash = unsafe { (entry as *const u32).read_unaligned() };
        match entry_hash.cmp(&hash) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                // SAFETY: each pointer is checked before it is read through.
                unsafe {
                    let comp = ((entry + 8) as *const u64).read_unaligned();
                    if !ptr_ok(comp) {
                        return false;
                    }
                    let vtbl = (comp as *const u64).read_unaligned();
                    if !ptr_ok(vtbl)
                        || ((vtbl + 0x28) as *const u64).read_unaligned()
                            != (base + HUD_STD_STATE_VFN) as u64
                    {
                        return false;
                    }
                    if ((comp + 0x3a) as *const u8).read() != 2
                        || ((comp + 0x38) as *const u16).read_unaligned() != 0
                    {
                        return false;
                    }
                    let vis = ((comp + 0x34) as *const u32).read_unaligned();
                    return (vis & 2) != 0 || (vis & 1) == 0;
                }
            }
        }
    }
    false
}

/// The HUD table, when it is there: `(entries, count)`.
unsafe fn hud_table(base: usize) -> Option<(u64, usize)> {
    // SAFETY: `base + UI_HUD_MGR` lies in the known build's `.data`; the
    // manager is checked before it is read through.
    unsafe {
        let mgr = ((base + UI_HUD_MGR) as *const u64).read_unaligned();
        if !ptr_ok(mgr) {
            return None;
        }
        let entries = ((mgr + 0x20) as *const u64).read_unaligned();
        let count = ((mgr + 0x28) as *const u16).read_unaligned() as usize;
        ((1..=4096).contains(&count) && ptr_ok(entries)).then_some((entries, count))
    }
}

/// Whether the title shows its weapon / equipment / radio wheel
/// (`hud_quick_select`), and no pause or shop menu.
pub fn is_radial_wheel_active() -> bool {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return false;
    }
    // SAFETY: `BASE` is set only for the known build; the RVAs lie in its `.data`.
    unsafe {
        if *((base + UI_FRONTEND_ACTIVE) as *const u8) != 0
            || *((base + USER_PAUSE) as *const u8) != 0
            || *((base + MENU_PAUSE) as *const u8) != 0
            || *((base + SYS_PAUSE) as *const u8) != 0
            || ((base + LOCAL_PLAYER) as *const u64).read_unaligned() == 0
        {
            return false;
        }
        if let Some((entries, count)) = hud_table(base) {
            if hud_comp_visible(base, entries, count, HUD_PAUSE_MENU)
                || hud_comp_visible(base, entries, count, HUD_SHOP_MENU)
            {
                return false;
            }
            return hud_comp_visible(base, entries, count, HUD_QUICK_SELECT);
        }
    }
    false
}

/// Whether the title is on a pause menu, the map, a front-end or modal
/// screen, or before the world (no local player yet): the mouse is then
/// let go. Never true for another build.
pub fn is_menu_or_paused() -> bool {
    menu_or_paused_cause().is_some()
}

/// Whether the title is on a pause menu, the map or a front-end screen, with a player in the world (for
/// `larp_gpu::pager`'s loan past a lowered stream budget).
fn paused_for_streaming() -> bool {
    matches!(menu_or_paused_cause(), Some(cause) if cause != "no_local_player")
}

/// The first check that makes [`is_menu_or_paused`] true, or `None`.
pub fn menu_or_paused_cause() -> Option<&'static str> {
    let base = READ_BASE.load(Ordering::Acquire);
    if base == 0 {
        return None;
    }
    // SAFETY: `READ_BASE` is set only for the known build; the RVAs lie in its `.data`.
    unsafe {
        if *((base + UI_FRONTEND_ACTIVE) as *const u8) != 0 {
            return Some("frontend");
        }
        if *((base + USER_PAUSE) as *const u8) != 0 {
            return Some("user_pause");
        }
        if *((base + MENU_PAUSE) as *const u8) != 0 {
            return Some("menu_pause");
        }
        if *((base + SYS_PAUSE) as *const u8) != 0 {
            return Some("sys_pause");
        }
        if ((base + LOCAL_PLAYER) as *const u64).read_unaligned() == 0 {
            return Some("no_local_player");
        }
        if let Some((entries, count)) = hud_table(base) {
            if hud_comp_visible(base, entries, count, HUD_PAUSE_MENU) {
                return Some("hud_pause_menu");
            }
            if hud_comp_visible(base, entries, count, HUD_SHOP_MENU) {
                return Some("hud_shop_menu");
            }
            if hud_comp_visible(base, entries, count, HUD_QUICK_SELECT) {
                return None;
            }
        }
        if ((base + EXTRA_PAUSE) as *const u32).read_unaligned() != 0 {
            return Some("extra_pause");
        }
        let modal_mgr = ((base + UI_MODAL_MGR) as *const u64).read_unaligned();
        if ptr_ok(modal_mgr) && ((modal_mgr + 0x14) as *const u32).read_unaligned() != 0 {
            return Some("modal");
        }
    }
    None
}

/// An entity's component from a `(stride, map, pools)` table.
unsafe fn ecs_slot_ptr(
    ent_idx: usize,
    stride: usize,
    map: u64,
    pools: u64,
    comp_id: usize,
) -> Option<u64> {
    if ent_idx == INVALID_HANDLE_IDX as usize
        || !(1..=512).contains(&stride)
        || comp_id >= stride
        || !ptr_ok_u16(map)
        || !ptr_ok(pools)
    {
        return None;
    }
    // SAFETY: `map` and `pools` were checked, and `comp_id < stride`.
    unsafe {
        let slot = (map as *const u16)
            .add(ent_idx * stride + comp_id)
            .read_unaligned();
        if slot == 0xffff {
            return None;
        }
        let pool_base = ((pools + (comp_id * 16) as u64) as *const u64).read_unaligned();
        let elem_size = ((pools + (comp_id * 16 + 8) as u64) as *const u64).read_unaligned();
        if !ptr_ok(pool_base) || !(1..=0x4_0000).contains(&elem_size) {
            return None;
        }
        let comp = pool_base.checked_add(u64::from(slot).checked_mul(elem_size)?)?;
        ptr_ok(comp).then_some(comp)
    }
}

unsafe fn ped_ecs_comp(base: usize, ped_handle: u32, comp_id: usize) -> Option<u64> {
    if (ped_handle & 0x003e_0000) != 0x0006_0000 {
        return None;
    }
    let ent_idx = (ped_handle & INVALID_HANDLE_IDX) as usize;
    // SAFETY: the table's three words lie in the known build's `.data`.
    unsafe {
        let stride = ((base + PED_COMP_STRIDE) as *const u32).read_unaligned() as usize;
        let map = ((base + PED_COMP_MAP) as *const u64).read_unaligned();
        let pools = ((base + PED_COMP_POOLS) as *const u64).read_unaligned();
        ecs_slot_ptr(ent_idx, stride, map, pools, comp_id)
    }
}

unsafe fn ped_from_pool_ref(base: usize, ped_ref: u32) -> Option<u64> {
    let idx = ped_ref & INVALID_HANDLE_IDX;
    if idx == INVALID_HANDLE_IDX {
        return None;
    }
    // SAFETY: the ped pool, checked word by word before it is read through.
    unsafe {
        let mut pool = ((base + PED_POOL) as *const u64).read_unaligned();
        if !ptr_ok(pool) {
            pool = ((base + ENTITY_POOL_PED) as *const u64).read_unaligned();
        }
        if !ptr_ok(pool) {
            return None;
        }
        let storage = (pool as *const u64).read_unaligned();
        let elem_size = u64::from(((pool + 0x08) as *const u32).read_unaligned());
        let flags_ptr = ((pool + 0x28) as *const u64).read_unaligned();
        let occ_mask = ((pool + 0x30) as *const u32).read_unaligned();
        if !ptr_ok(storage)
            || !ptr_ok(flags_ptr)
            || occ_mask == 0
            || !(1..=0x4_0000).contains(&elem_size)
        {
            return None;
        }
        let flag = ((flags_ptr + u64::from(idx) * 4) as *const u32).read_unaligned();
        if (flag & occ_mask) != occ_mask || (flag & 0x07fe_0000) != (ped_ref & 0xfffe_0000) {
            return None;
        }
        let ped = storage.checked_add(u64::from(idx).checked_mul(elem_size)?)?;
        (ptr_ok(ped) && ((ped + 0x30) as *const u8).read() == ENTITY_TYPE_PED).then_some(ped)
    }
}

unsafe fn vehicle_ped_is_in(base: usize, local_player: u64, ped_handle: u32) -> Option<u64> {
    if !ptr_ok(local_player) {
        return None;
    }
    // SAFETY: every pointer is checked before it is read through.
    unsafe {
        if ((local_player + 0x30) as *const u8).read() != ENTITY_TYPE_PED {
            return None;
        }
        if let Some(comp47) = ped_ecs_comp(base, ped_handle, PED_COMP_VEHICLE) {
            let flags = ((comp47 + 0x10) as *const u32).read_unaligned();
            let veh = ((comp47 + 0x898) as *const u64).read_unaligned();
            if (flags & PED_IN_VEHICLE_BIT) != 0
                && ptr_ok(veh)
                && ((veh + 0x30) as *const u8).read() == ENTITY_TYPE_VEHICLE
            {
                return Some(veh);
            }
        }
        if let Some(comp46) = ped_ecs_comp(base, ped_handle, PED_COMP_VEH_ALT)
            && (((comp46 + 0xdb2) as *const u8).read() & 1) != 0
        {
            let veh = ((comp46 + 0xda0) as *const u64).read_unaligned();
            if ptr_ok(veh) && ((veh + 0x30) as *const u8).read() == ENTITY_TYPE_VEHICLE {
                return Some(veh);
            }
        }
        None
    }
}

unsafe fn veh_seat_comp(base: usize, veh_handle: u32) -> Option<u64> {
    if (veh_handle & 0x003e_0000) != 0x0004_0000 {
        return None;
    }
    let ent_idx = (veh_handle & INVALID_HANDLE_IDX) as usize;
    if ent_idx == INVALID_HANDLE_IDX as usize {
        return None;
    }
    let type_idx = ((veh_handle >> 17) & 0x1f) as usize;
    // SAFETY: the component registry lies in the known build's `.data`.
    unsafe {
        let reg = base + GLOBAL_COMP_REGISTRY + type_idx * GLOBAL_COMP_REG_STRIDE;
        let stride = ((reg + 0x14) as *const u32).read_unaligned() as usize;
        let comp_slot = *((reg + VEH_SEAT_COMP_SLOT_OFF) as *const u8) as usize;
        if comp_slot == 0xff {
            return None;
        }
        let map = ((reg + 0x20) as *const u64).read_unaligned();
        let pools = ((reg + 0x30) as *const u64).read_unaligned();
        ecs_slot_ptr(ent_idx, stride, map, pools, comp_slot)
    }
}

unsafe fn is_ped_driver_of_vehicle(base: usize, veh: u64, local_player: u64) -> bool {
    // SAFETY: `veh` was checked by the caller; the seat manager is resolved and checked.
    unsafe {
        let veh_handle = ((veh + 0x9c) as *const u32).read_unaligned();
        let Some(seat_comp) = veh_seat_comp(base, veh_handle) else {
            return false;
        };
        let seat_mgr = seat_comp + 0x40;
        let driver_seat = *(seat_mgr as *const u8) as usize;
        if driver_seat > 0x0f {
            return false;
        }
        let ped_ref = ((seat_mgr + 0x44 + (driver_seat * 4) as u64) as *const u32).read_unaligned();
        ped_from_pool_ref(base, ped_ref) == Some(local_player)
    }
}

unsafe fn is_aircraft_vehicle(veh: u64) -> bool {
    let veh = veh & !0x0f;
    if !ptr_ok(veh) {
        return false;
    }
    // SAFETY: the vehicle's model info is checked before it is read.
    unsafe {
        let model_info = ((veh + 0x20) as *const u64).read_unaligned();
        if !ptr_ok(model_info)
            || (((model_info + 0x99) as *const u8).read() & MODEL_TYPE_MASK) != MODEL_TYPE_VEHICLE
        {
            return false;
        }
        let veh_type = ((model_info + VEH_MODEL_TYPE_OFF) as *const u32).read_unaligned();
        veh_type <= 6 && ((VEH_TYPE_AIRCRAFT_MASK >> veh_type) & 1) != 0
    }
}

unsafe fn vehicle_seat_for_player(base: usize, local_player: u64) -> VehicleSeat {
    if !ptr_ok(local_player) {
        return VehicleSeat::None;
    }
    // SAFETY: `local_player` is checked before its handle is read.
    unsafe {
        let ped_handle = ((local_player + 0x9c) as *const u32).read_unaligned();
        let Some(veh) = vehicle_ped_is_in(base, local_player, ped_handle) else {
            return VehicleSeat::None;
        };
        if is_ped_driver_of_vehicle(base, veh, local_player) {
            if is_aircraft_vehicle(veh) {
                VehicleSeat::AircraftPilot
            } else {
                VehicleSeat::Driver
            }
        } else {
            VehicleSeat::Passenger
        }
    }
}

/// The local player's vehicle seat (read-only, for the 8 ms input poll).
pub fn vehicle_seat() -> VehicleSeat {
    let base = READ_BASE.load(Ordering::Acquire);
    let seat = if base == 0 || is_menu_or_paused() {
        VehicleSeat::None
    } else {
        // SAFETY: `READ_BASE` is set only for the known build; `LOCAL_PLAYER` lies in its `.data`.
        unsafe {
            vehicle_seat_for_player(base, ((base + LOCAL_PLAYER) as *const u64).read_unaligned())
        }
    };
    let code = match seat {
        VehicleSeat::None => 0,
        VehicleSeat::Driver => 1,
        VehicleSeat::Passenger => 2,
        VehicleSeat::AircraftPilot => 3,
    };
    if LAST_LOGGED_SEAT.swap(code, Ordering::Relaxed) != code {
        tracing::info!(?seat, "mouse and keyboard: vehicle seat changed");
    }
    seat
}

/// Puts in the native mouse camera when mouse and keyboard is on and the
/// image is build 1.0.2.1 (its hook's prologue matches).
///
/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(base: usize, hash: &str) {
    // (also with mouse and keyboard off at the start: the F10 menu may turn it on; the hook
    // acts only while it is on, `look_returned`)
    let found = bytes(base, LOOK_PULL, LOOK_PULL_PROLOGUE.len());
    if found != LOOK_PULL_PROLOGUE {
        tracing::warn!(
            ?found,
            "mouse and keyboard: the title's look function differs (another build?): no mouse camera, no menu or seat checks"
        );
        return;
    }
    READ_BASE.store(base, Ordering::Release);
    // The pager lends past a lowered stream budget while the title is on a menu or the map (not while it
    // loads, before there is a player).
    larp_gpu::pager::set_paused_probe(paused_for_streaming);
    if !mnk::native_mouse_allowed() {
        tracing::info!("mouse and keyboard: native mouse camera off (LARP_NATIVE_MOUSE=0)");
        return;
    }
    let stub = match callhook::after_stub(look_returned) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "mouse and keyboard: no mouse camera (after_stub failed)");
            return;
        }
    };
    AFTER.store(stub, Ordering::Relaxed);
    BASE.store(base, Ordering::Release);
    if hash == "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93" {
        // SAFETY: exact supported build, before title threads start.
        unsafe {
            install_menus(base);
            minigame::install(base);
        };
    }
    // SAFETY: the caller's promise; `hook_entry` checks the 8-byte prologue again.
    match unsafe { callhook::hook_entry(base + LOOK_PULL, &LOOK_PULL_PROLOGUE, look_entered) } {
        Ok(()) => tracing::info!(
            at = format_args!("{:#x}", PREFERRED + LOOK_PULL),
            sens = mnk::mouse_sensitivity(),
            invert_y = mnk::mouse_invert_y(),
            "mouse and keyboard: native mouse camera hook installed (let go on menus; F6 toggles; [ and ] sensitivity)"
        ),
        Err(e) => {
            BASE.store(0, Ordering::Release);
            tracing::warn!(error = %e, "mouse and keyboard: mouse camera hook not placed");
        }
    }
}

// Mouse port from VGLALALA/vodka-rdna v1.2.1 (Darner), GPL-3.0. Adapted for larp-amd 4.6.1.
use crate::modules::gameinput::mnk::now_us;
use std::sync::atomic::{AtomicBool, AtomicU64};
static LAST_LOOK_US: AtomicU64 = AtomicU64::new(0);
static LOOK_LOCKED_BY_BLOCK: AtomicBool = AtomicBool::new(false);

pub(crate) fn reset_camera_lock() {
    LAST_LOOK_US.store(0, Ordering::Relaxed);
    LOOK_LOCKED_BY_BLOCK.store(false, Ordering::Relaxed);
}

pub(crate) fn minigame_controls_active() -> bool {
    minigame::active()
}

pub(crate) fn camera_locked_for_minigame() -> bool {
    let last = LAST_LOOK_US.load(Ordering::Relaxed);
    minigame::active()
        || LOOK_LOCKED_BY_BLOCK.load(Ordering::Relaxed)
        || (last != 0 && now_us().saturating_sub(last) >= 250_000)
}

// ---- The map and the menus (Darner's map and fwui hooks) ----

const MAP_MGR: usize = 0x074f_c260;
const MAP_INPUT_HANDLER_VTABLE: usize = 0x061b_ae50;
const MAP_UPDATE_ENTRY: usize = 0x0232_2ea0;
const MAP_UPDATE_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
const MAP_BIND_INPUT: usize = 0x0232_3df0;
const MAP_BIND_PROLOGUE: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40];
const MAP_UNBIND_INPUT: usize = 0x0232_2a20;
const MAP_UNBIND_PROLOGUE: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x20];
const MAP_UNBIND_CHECK: [u8; 10] = [0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0x79, 0x48, 0x00];
const MAP_DTOR_ENTRY: usize = 0x0232_2dc0;
const MAP_DTOR_PROLOGUE: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28];
const MAP_GET_CAM_SITE: usize = 0x0232_2ec3;
const MAP_GET_CAM_TARGET: usize = 0x0232_4020;
const MAP_CENTER_CURSOR_SITE: usize = 0x0232_3392;
const MAP_ADD_TARGET_DELTA: usize = 0x022d_aac0;
const MAP_ADD_TARGET_DELTA_PROLOGUE: [u8; 5] = [0x56, 0x48, 0x83, 0xec, 0x60];
const MAP_ZOOM_STEP_PIVOT: usize = 0x022d_af20;
const MAP_ZOOM_STEP_PIVOT_PROLOGUE: [u8; 12] = [
    0x48, 0x83, 0xec, 0x28, 0x48, 0x83, 0xb9, 0xc0, 0x01, 0x00, 0x00, 0x00,
];
const MAP_SCREEN_NORM_TO_WORLD: usize = 0x022d_a8c0;
const MAP_SCREEN_NORM_TO_WORLD_PROLOGUE: [u8; 8] = [0x56, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xce];
const MAP_SET_INTERIOR_MODE: usize = 0x022d_a980;
const MAP_SET_INTERIOR_MODE_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48];
const MAP_ON_DRAG_POST: usize = 0x022c_9be0;
const MAP_ON_DRAG_POST_PROLOGUE: [u8; 8] = [0x56, 0x48, 0x83, 0xec, 0x40, 0xc4, 0xe2, 0x79];
const MAP_SET_CURSOR_NORM: usize = 0x0232_46d0;
const MAP_SET_CURSOR_NORM_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x50, 0xc5];
const MAP_INIT_CURSOR: usize = 0x0232_4060;
const MAP_INIT_CURSOR_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x48, 0x48, 0x89];
const MAP_SET_CURSOR_ACTIVE: usize = 0x0232_40c0;
const MAP_SET_CURSOR_ACTIVE_PROLOGUE: [u8; 8] = [0x48, 0x81, 0xc1, 0x59, 0x01, 0x00, 0x00, 0x45];
const MAP_MARK_PANNED: usize = 0x0232_4120;
const MAP_MARK_PANNED_PROLOGUE: [u8; 8] = [0x38, 0x91, 0x5b, 0x01, 0x00, 0x00, 0x75, 0x01];
const MAP_MGR_RESET_IDLE: usize = 0x022d_dfc0;
const MAP_MGR_RESET_IDLE_PROLOGUE: [u8; 8] = [0xc7, 0x81, 0xb8, 0x04, 0x00, 0x00, 0x00, 0x00];
/// The map counts as open this long after its handler last updated.
const MAP_UPDATE_STALE_US: u64 = 250_000;
/// Map drag: Darner's default 2.5, at which the map follows the cursor 1:1.
const MAP_DRAG_SENS: f32 = 2.5;

const UI_SCREENS_LOOP: usize = 0x022b_f310;
const UI_SCREENS_LOOP_PROLOGUE: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20];
const FWUI_GET_BOUNDS: usize = 0x0108_abf0;
const FWUI_GET_BOUNDS_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x40, 0x48];
const FWUI_IS_FOCUSABLE_1: usize = 0x0232_f250;
const FWUI_IS_FOCUSABLE_1_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d];
const FWUI_IS_FOCUSABLE_2: usize = 0x02a2_95f0;
const FWUI_IS_FOCUSABLE_2_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d];
const FWUI_DYN_LIST_WIDGET: usize = 0x008e_84e0;
const FWUI_DYN_LIST_WIDGET_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d];
const FWUI_LIST_ITEM_ID0: usize = 0x02a2_bc50;
const FWUI_LIST_ITEM_ID0_PROLOGUE: [u8; 8] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x89, 0xd6];
const FWUI_CTRL_PROCESS_FOCUS: usize = 0x0232_e580;
const FWUI_CTRL_PROCESS_FOCUS_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57];
const FWUI_CTRL_SET_TARGET: usize = 0x0232_f300;
const FWUI_CTRL_SET_TARGET_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
const FWUI_MGR_PROCESS_FOCUS: usize = 0x02a2_8670;
const FWUI_MGR_PROCESS_FOCUS_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
const FWUI_MGR_SET_TARGET: usize = 0x02a2_8820;
const FWUI_MGR_SET_TARGET_PROLOGUE: [u8; 8] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57];

static MAP_CAM_AFTER: AtomicUsize = AtomicUsize::new(0);
static LIVE_MAP_HANDLER: AtomicUsize = AtomicUsize::new(0);
static LIVE_MAP_CAM: AtomicUsize = AtomicUsize::new(0);
static LAST_MAP_UPDATE_US: AtomicU64 = AtomicU64::new(0);
static MAP_HOOKED: AtomicBool = AtomicBool::new(false);
static MAP_ZOOM_HOOKED: AtomicBool = AtomicBool::new(false);
static MAP_HELPERS_OK: AtomicBool = AtomicBool::new(false);
static MAP_RAYCAST_OK: AtomicBool = AtomicBool::new(false);
static LOGGED_MAP: AtomicBool = AtomicBool::new(false);
/// The menus' and the map's mouse is on (`MenuMouse`, its hooks tried).
static MENUS_ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Active `get_map_cam` calls from the map's update on this thread: the real return.
    static MAP_CAM_CALLS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

use crate::modules::gameinput::menumouse::{self as mm, UiMode};

/// What the mouse is for now: the map, a menu, or the world (also with F10
/// open, or without the hooks).
pub fn ui_mode() -> UiMode {
    if !MENUS_ON.load(Ordering::Relaxed)
        || !mnk::native_mouse_enabled()
        || crate::settings::is_open()
    {
        return UiMode::None;
    }
    if map_active() {
        return UiMode::Map;
    }
    if is_menu_or_paused() {
        UiMode::Menu
    } else {
        UiMode::None
    }
}

/// The wheel zooms the map about the cursor (else the triggers zoom it).
pub fn map_zoom_hooked() -> bool {
    MAP_ZOOM_HOOKED.load(Ordering::Relaxed)
}

fn image_bytes(base: usize, rva: usize, n: usize) -> &'static [u8] {
    // SAFETY: inside the image of the supported build (its offsets).
    unsafe { std::slice::from_raw_parts((base + rva) as *const u8, n) }
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Vec4([f32; 4]);

#[repr(C)]
struct HitTarget {
    widget: u64,
    slot_idx: i32,
    sub_idx: i32,
    item_id0: i32,
    item_id1: i32,
}

impl HitTarget {
    fn widget(widget: u64) -> Self {
        Self {
            widget,
            slot_idx: -1,
            sub_idx: -1,
            item_id0: -1,
            item_id1: -1,
        }
    }
}

unsafe fn widget_from_holder(holder: u64) -> Option<u64> {
    if !ptr_ok(holder) {
        return None;
    }
    // SAFETY: a widget holder (`0x14530dc70` reads `+0x10`).
    let w = unsafe { ((holder + 0x10) as *const u64).read_unaligned() };
    ptr_ok(w).then_some(w)
}

unsafe fn widget_visible(w: u64) -> bool {
    if !ptr_ok(w) {
        return false;
    }
    // SAFETY: an `fwuiWidget`; as `0x14530e200` reads its visibility.
    unsafe {
        ptr_ok((w as *const u64).read_unaligned())
            && ((w + 0x148) as *const u32).read_unaligned() & 0x400 == 0
            && ((w + 0x153) as *const u8).read() == 1
            && ((w + 0x155) as *const u8).read() == 1
    }
}

unsafe fn map_handler_bound(base: usize, handler: u64) -> bool {
    if base == 0 || !ptr_ok(handler) {
        return false;
    }
    // SAFETY: checked pointer; the handler's vtable, its behaviour active
    // (`+0x3c`) and its input bound (`+0x48`).
    unsafe {
        (handler as *const u64).read_unaligned() == (base + MAP_INPUT_HANDLER_VTABLE) as u64
            && ((handler + 0x3c) as *const u8).read() != 0
            && ptr_ok(((handler + 0x48) as *const u64).read_unaligned())
    }
}

unsafe fn map_active_at(base: usize, handler: u64, cam: u64, recent: bool) -> bool {
    // SAFETY: the handler checked first; the camera a visible widget with a viewport.
    unsafe {
        if !recent || !map_handler_bound(base, handler) {
            return false;
        }
        let cam = if ptr_ok(cam) && cam & 0x0f == 0 {
            cam
        } else {
            match widget_from_holder(((handler + 0x30) as *const u64).read_unaligned()) {
                Some(c) => c,
                None => return false,
            }
        };
        widget_visible(cam) && ptr_ok(((cam + 0x1c0) as *const u64).read_unaligned())
    }
}

/// The title's map is open and updating.
pub fn map_active() -> bool {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || !MAP_HOOKED.load(Ordering::Relaxed) {
        return false;
    }
    let last = LAST_MAP_UPDATE_US.load(Ordering::Acquire);
    let recent = last != 0 && now_us().saturating_sub(last) <= MAP_UPDATE_STALE_US;
    // SAFETY: the image of the supported build.
    unsafe {
        map_active_at(
            base,
            LIVE_MAP_HANDLER.load(Ordering::Acquire) as u64,
            LIVE_MAP_CAM.load(Ordering::Acquire) as u64,
            recent,
        )
    }
}

fn forget_map() {
    LIVE_MAP_HANDLER.store(0, Ordering::Release);
    LIVE_MAP_CAM.store(0, Ordering::Release);
    LAST_MAP_UPDATE_US.store(0, Ordering::Release);
    mm::set_map_cursor_active(false);
}

unsafe extern "C" fn map_update_entered(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let handler = unsafe { (*regs).rcx };
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: checked pointers.
    unsafe {
        if base == 0
            || !ptr_ok(handler)
            || (handler as *const u64).read_unaligned() != (base + MAP_INPUT_HANDLER_VTABLE) as u64
        {
            return;
        }
        if map_handler_bound(base, handler) {
            LIVE_MAP_HANDLER.store(handler as usize, Ordering::Release);
            LAST_MAP_UPDATE_US.store(now_us().max(1), Ordering::Release);
        } else if LIVE_MAP_HANDLER.load(Ordering::Relaxed) == handler as usize {
            forget_map();
        }
    }
}

unsafe extern "C" fn map_bind_entered(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let handler = unsafe { (*regs).rcx };
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: checked pointers.
    unsafe {
        if !map_handler_bound(base, handler) {
            return;
        }
        LIVE_MAP_HANDLER.store(handler as usize, Ordering::Release);
        LAST_MAP_UPDATE_US.store(now_us().max(1), Ordering::Release);
        if let Some(cam) = widget_from_holder(((handler + 0x30) as *const u64).read_unaligned())
            && cam & 0x0f == 0
        {
            LIVE_MAP_CAM.store(cam as usize, Ordering::Release);
        }
    }
}

unsafe extern "C" fn map_unbound(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let handler = unsafe { (*regs).rcx as usize };
    if handler != 0 && LIVE_MAP_HANDLER.load(Ordering::Acquire) == handler {
        forget_map();
    }
}

/// The map re-centres its cursor (`call MAP_SET_CURSOR_NORM` at
/// `0x142323392`): to the mouse's, while the mouse has the map.
unsafe extern "C" fn map_center_cursor_before(regs: *mut Regs) {
    if ui_mode() != UiMode::Map || !mm::map_cursor_active() {
        return;
    }
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &*regs };
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || !ptr_ok(regs.rcx) || !ptr_ok(regs.rdx) {
        return;
    }
    // SAFETY: `rdx` the call's cursor buffer (`[f32; 4]` on its stack).
    unsafe {
        (regs.rdx as *mut [f32; 2]).write_unaligned(mm::cursor_norm());
        if MAP_HELPERS_OK.load(Ordering::Relaxed) && ((regs.rcx + 0x159) as *const u8).read() == 0 {
            let set_active: unsafe extern "C" fn(u64, u8) =
                std::mem::transmute(base + MAP_SET_CURSOR_ACTIVE);
            set_active(regs.rcx, 1);
        }
    }
}

unsafe extern "C" fn map_get_cam_before(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers and return slot.
    let regs = unsafe { &mut *regs };
    MAP_CAM_CALLS.with(|c| c.borrow_mut().push(regs.ret));
    regs.ret = MAP_CAM_AFTER.load(Ordering::Relaxed) as u64;
}

unsafe fn ensure_map_cursor(base: usize, handler: u64) {
    if !MAP_HELPERS_OK.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: a live handler on the map's thread; as `0x1423237a6` starts its cursor.
    unsafe {
        if ((handler + 0x159) as *const u8).read() == 0 {
            let init: unsafe extern "C" fn(u64) = std::mem::transmute(base + MAP_INIT_CURSOR);
            let set_active: unsafe extern "C" fn(u64, u8) =
                std::mem::transmute(base + MAP_SET_CURSOR_ACTIVE);
            init(handler);
            set_active(handler, 1);
        }
    }
}

unsafe fn after_pan_or_zoom(base: usize, handler: u64, cam: u64) {
    if !MAP_HELPERS_OK.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: live handler and camera; the helpers' prologues checked.
    unsafe {
        ((cam + 0x48b) as *mut u8).write(2);
        let on_drag_post: unsafe extern "C" fn(u64) = std::mem::transmute(base + MAP_ON_DRAG_POST);
        on_drag_post(cam);
        let mgr = ((base + MAP_MGR) as *const u64).read_unaligned();
        if ptr_ok(mgr) {
            let reset_idle: unsafe extern "C" fn(u64) =
                std::mem::transmute(base + MAP_MGR_RESET_IDLE);
            reset_idle(mgr);
        }
        let mark_panned: unsafe extern "C" fn(u64, u8) =
            std::mem::transmute(base + MAP_MARK_PANNED);
        mark_panned(handler, 1);
    }
}

unsafe fn cancel_pan_lerp(cam: u64) {
    // SAFETY: a live camera.
    unsafe {
        if ((cam + 0x350) as *const u32).read_unaligned() != 0 {
            ((cam + 0x350) as *mut u32).write_unaligned(0);
            ((cam + 0x478) as *mut u32).write_unaligned(0);
        }
    }
}

/// A drag as the world's motion under the cursor: both cursor points cast
/// onto the map's plane.
unsafe fn drag_world_delta(base: usize, cam: u64, step: mm::DragStep) -> Option<[f32; 2]> {
    if !MAP_RAYCAST_OK.load(Ordering::Relaxed) || step.prev_norm == step.cur_norm {
        return None;
    }
    let safe = |p: [f32; 2]| (0.02..=0.98).contains(&p[0]) && (0.12..=0.98).contains(&p[1]);
    let (a, b) = if safe(step.prev_norm) && safe(step.cur_norm) {
        (step.prev_norm, step.cur_norm)
    } else {
        let dx = (step.cur_norm[0] - step.prev_norm[0]).clamp(-0.8, 0.8);
        let dy = (step.cur_norm[1] - step.prev_norm[1]).clamp(-0.7, 0.7);
        (
            [0.5 - 0.5 * dx, 0.5 - 0.5 * dy],
            [0.5 + 0.5 * dx, 0.5 + 0.5 * dy],
        )
    };
    // SAFETY: a live camera; the cast's prologue checked.
    unsafe {
        let viewport = ((cam + 0x1c0) as *const u64).read_unaligned();
        let plane = ((cam + 0x308) as *const f32).read_unaligned();
        if !ptr_ok(viewport) || !plane.is_finite() {
            return None;
        }
        let to_world: unsafe extern "C" fn(u64, *const [f32; 4], f32, *mut [f32; 4]) -> u8 =
            std::mem::transmute(base + MAP_SCREEN_NORM_TO_WORLD);
        let (pa, pb) = (Vec4([a[0], a[1], 0.0, 0.0]), Vec4([b[0], b[1], 0.0, 0.0]));
        let (mut wa, mut wb) = (Vec4([f32::NAN; 4]), Vec4([f32::NAN; 4]));
        if to_world(viewport, &pa.0, plane, &mut wa.0) == 0
            || to_world(viewport, &pb.0, plane, &mut wb.0) == 0
        {
            return None;
        }
        let k = MAP_DRAG_SENS / 2.5;
        let (dx, dy) = ((wa.0[0] - wb.0[0]) * k, (wa.0[1] - wb.0[1]) * k);
        (dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0) && dx.hypot(dy) <= 8_000.0)
            .then_some([dx, dy])
    }
}

/// Without the cast: pixels rotated by the map's heading over its zoom.
fn drag_pixels_delta(dx: i32, dy: i32, heading_deg: f32, zoom: f32) -> [f32; 2] {
    let (u, v) = (-(dx as f32), dy as f32);
    let zoom = if zoom.is_finite() && zoom > 0.05 {
        zoom
    } else {
        1.0
    };
    let (s, c) = if heading_deg.is_finite() {
        heading_deg.to_radians().sin_cos()
    } else {
        (0.0, 1.0)
    };
    let k = MAP_DRAG_SENS / zoom;
    [(u * c + v * s) * k, (v * c - u * s) * k]
}

unsafe extern "C" fn map_cam_returned(rax: u64, slot: *mut u64) {
    let Some(ret) = MAP_CAM_CALLS.with(|c| c.borrow_mut().pop()) else {
        std::process::abort();
    };
    // SAFETY: the stub's return-address slot.
    unsafe { *slot = ret };
    let base = BASE.load(Ordering::Acquire);
    let handler = LIVE_MAP_HANDLER.load(Ordering::Acquire) as u64;
    let cam = rax;
    // SAFETY: pointers checked before the map's state is read.
    if base == 0
        || !ptr_ok(cam)
        || cam & 0x0f != 0
        || !unsafe { map_active_at(base, handler, cam, true) }
    {
        let _ = (mm::take_drag(), mm::take_zoom_wheel());
        return;
    }
    LIVE_MAP_CAM.store(cam as usize, Ordering::Release);
    LAST_MAP_UPDATE_US.store(now_us().max(1), Ordering::Release);
    if !LOGGED_MAP.swap(true, Ordering::Relaxed) {
        tracing::info!("menu mouse: the map is open, its cursor follows the mouse");
    }
    if ui_mode() != UiMode::Map {
        let _ = (mm::take_drag(), mm::take_zoom_wheel());
        return;
    }
    // Opening: what is queued waits.
    // SAFETY: a live camera.
    if unsafe { ((cam + 0x450) as *const u32).read_unaligned() } != 0 {
        return;
    }
    let drag = mm::take_drag();
    let wheel = mm::take_zoom_wheel();
    let follow = mm::map_cursor_active();
    if !follow && drag.is_none() && wheel == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: handler and camera live on this, the map's, thread; every
        // function called had its prologue checked at install.
        unsafe {
            if follow && MAP_HELPERS_OK.load(Ordering::Relaxed) {
                ensure_map_cursor(base, handler);
                // Not locked onto a blip or pulled toward one while the mouse points.
                ((cam + 0x48b) as *mut u8).write(2);
                let norm = mm::cursor_norm();
                let set_norm: unsafe extern "C" fn(u64, *const [f32; 2]) =
                    std::mem::transmute(base + MAP_SET_CURSOR_NORM);
                let set_active: unsafe extern "C" fn(u64, u8) =
                    std::mem::transmute(base + MAP_SET_CURSOR_ACTIVE);
                set_norm(handler, &norm);
                set_active(handler, 1);
            }
            if let Some(step) = drag {
                ensure_map_cursor(base, handler);
                cancel_pan_lerp(cam);
                let delta = drag_world_delta(base, cam, step).unwrap_or_else(|| {
                    let heading = ((cam + 0x238) as *const f32).read_unaligned();
                    let zoom = ((cam + 0x314) as *const f32).read_unaligned();
                    drag_pixels_delta(step.dx_px, step.dy_px, heading, zoom)
                });
                if delta.iter().all(|d| d.is_finite()) && delta != [0.0, 0.0] {
                    let d = Vec4([delta[0], delta[1], 0.0, 0.0]);
                    let add: unsafe extern "C" fn(u64, *const [f32; 4]) -> u8 =
                        std::mem::transmute(base + MAP_ADD_TARGET_DELTA);
                    let _ = add(cam, &d.0);
                    after_pan_or_zoom(base, handler, cam);
                }
            }
            if wheel != 0 && MAP_ZOOM_HOOKED.load(Ordering::Relaxed) {
                ensure_map_cursor(base, handler);
                cancel_pan_lerp(cam);
                if ((cam + 0x3cc) as *const u8).read() != 0 {
                    // An interior's map: out of it on a wheel down (unless the title locks it).
                    let mgr = ((base + MAP_MGR) as *const u64).read_unaligned();
                    let locked = ptr_ok(mgr) && ((mgr + 0x486) as *const u8).read() != 0;
                    if wheel < 0 && !locked && MAP_HELPERS_OK.load(Ordering::Relaxed) {
                        let set_interior: unsafe extern "C" fn(u64, u8, u8) =
                            std::mem::transmute(base + MAP_SET_INTERIOR_MODE);
                        let set_active: unsafe extern "C" fn(u64, u8) =
                            std::mem::transmute(base + MAP_SET_CURSOR_ACTIVE);
                        set_interior(cam, 0, 1);
                        set_active(handler, 1);
                        after_pan_or_zoom(base, handler, cam);
                    }
                } else {
                    let factor = 1.24_f32.powf((wheel as f32 / 120.0).clamp(-12.0, 12.0));
                    if factor.is_finite() && factor > 0.0 {
                        let [x, y] = mm::cursor_norm();
                        let pivot = Vec4([x, y, 0.0, 0.0]);
                        let zoom: unsafe extern "C" fn(u64, f32, *const [f32; 4]) -> u8 =
                            std::mem::transmute(base + MAP_ZOOM_STEP_PIVOT);
                        let _ = zoom(cam, factor, &pivot.0);
                        after_pan_or_zoom(base, handler, cam);
                    }
                }
            }
        }
    });
}

unsafe fn focus_input_active(node: u64) -> bool {
    // SAFETY: checked pointers; as `0x14232f2f0`.
    unsafe {
        ptr_ok(node) && {
            let p = ((node + 0x48) as *const u64).read_unaligned();
            ptr_ok(p) && ((p + 0x20) as *const u8).read() != 0
        }
    }
}

unsafe fn top_root_widget(mut w: u64) -> u64 {
    for _ in 0..16 {
        // SAFETY: checked pointers; the parent at `+0x70`.
        let parent = unsafe { ((w + 0x70) as *const u64).read_unaligned() };
        if !ptr_ok(parent) || parent == w {
            break;
        }
        w = parent;
    }
    w
}

unsafe fn widget_bounds(base: usize, w: u64) -> Option<[f32; 4]> {
    let mut rect = Vec4::default();
    // SAFETY: a live widget; the prologue checked.
    unsafe {
        let get: unsafe extern "C" fn(u64, *mut [f32; 4]) =
            std::mem::transmute(base + FWUI_GET_BOUNDS);
        get(w, &mut rect.0);
    }
    (rect.0.iter().all(|v| v.is_finite()) && rect.0[2] > 1e-4 && rect.0[3] > 1e-4).then_some(rect.0)
}

/// The area of `rect` (x, y, w, h) if it holds the point.
fn rect_area_at(rect: [f32; 4], px: f32, py: f32) -> Option<f32> {
    let [x, y, w, h] = rect;
    const EPS: f32 = 0.001;
    (w > 0.0 && h > 0.0 && px >= x - EPS && px <= x + w + EPS && py >= y - EPS && py <= y + h + EPS)
        .then_some(w * h)
}

#[derive(Clone, Copy)]
enum Hover {
    /// A focus controller's (`mgr == false`) or a focus manager's widget.
    Widget { mgr: bool, root: u64, widget: u64 },
    /// An item of a list.
    ListItem {
        mgr: bool,
        root: u64,
        list: u64,
        list_widget: u64,
        id0: i32,
    },
}

/// The smallest under the cursor wins.
fn consider(best: &mut Option<(f32, Hover)>, area: f32, hover: Hover) {
    if area > 0.0 && best.is_none_or(|(a, _)| area < a) {
        *best = Some((area, hover));
    }
}

/// Highlight background vtable present as a direct child of selectable Pause and
/// Settings list rows on build `1.0.2.1` (Settings group headers and separators
/// omit it; focusing a header snaps list selection back to item 0).
const ROW_HIGHLIGHT_VTABLE: u64 = 0x061a_0f90;

/// Whether `r` lies entirely inside `clip` (with a 2 px tolerance); no clip = yes.
/// Prevents hovering a partially scrolled row at a list's edge from causing the
/// game to auto-scroll and oscillate between two rows under a still cursor.
fn rect_inside(r: [f32; 4], clip: Option<[f32; 4]>) -> bool {
    let Some([cx, cy, cw, ch]) = clip else {
        return true;
    };
    let [x, y, w, h] = r;
    const SLACK: f32 = 2.0;
    x >= cx - SLACK && y >= cy - SLACK && x + w <= cx + cw + SLACK && y + h <= cy + ch + SLACK
}

unsafe fn row_has_highlight(base: usize, row: u64) -> bool {
    if !ptr_ok(row) {
        return false;
    }
    let target = (base as u64).wrapping_add(ROW_HIGHLIGHT_VTABLE);
    // SAFETY: live widget checked with `ptr_ok`; child count/array at +0x16c/+0x170.
    unsafe {
        let count = ((row + 0x16c) as *const i32).read_unaligned();
        let children = ((row + 0x170) as *const u64).read_unaligned();
        if !(1..=64).contains(&count) || !ptr_ok(children) {
            return false;
        }
        for i in 0..count as usize {
            let child = ((children + (i * 8) as u64) as *const u64).read_unaligned();
            if ptr_ok(child) && (child as *const u64).read_unaligned() == target {
                return true;
            }
        }
        false
    }
}

unsafe fn hovered_list_item(
    base: usize,
    root: u64,
    px: f32,
    py: f32,
    depth: usize,
    clip: Option<[f32; 4]>,
) -> Option<(i32, f32)> {
    // SAFETY: live widgets; the prologues checked.
    unsafe {
        if depth > 5 || !widget_visible(root) {
            return None;
        }
        let count = ((root + 0x16c) as *const i32).read_unaligned();
        let children = ((root + 0x170) as *const u64).read_unaligned();
        if !(1..=512).contains(&count) || !ptr_ok(children) {
            return None;
        }
        let dyn_list: unsafe extern "C" fn(u64) -> u64 =
            std::mem::transmute(base + FWUI_DYN_LIST_WIDGET);
        let item_id0: unsafe extern "C" fn(u64, i32) -> i32 =
            std::mem::transmute(base + FWUI_LIST_ITEM_ID0);
        let is_list = dyn_list(root) != 0;
        // Only filter out non-highlight rows (Settings headers/separators) when the
        // list actually uses the selectable highlight child vtable; other lists keep
        // normal fallback hover behavior.
        let filter_highlight = is_list
            && (0..count as usize).any(|i| {
                let c = ((children + (i * 8) as u64) as *const u64).read_unaligned();
                widget_visible(c) && row_has_highlight(base, c)
            });
        let mut best: Option<(i32, f32)> = None;
        for i in 0..count as usize {
            let child = ((children + (i * 8) as u64) as *const u64).read_unaligned();
            if !widget_visible(child) {
                continue;
            }
            if let Some((id, area)) = hovered_list_item(base, child, px, py, depth + 1, clip)
                && best.is_none_or(|(_, a)| area < a)
            {
                best = Some((id, area));
            }
            if is_list
                && (!filter_highlight || row_has_highlight(base, child))
                && let Some(bounds) = widget_bounds(base, child)
                && rect_inside(bounds, clip)
                && let Some(area) = rect_area_at(bounds, px, py)
                && best.is_none_or(|(_, a)| area < a)
            {
                let id = item_id0(root, i as i32);
                if id != -1 {
                    best = Some((id, area));
                }
            }
        }
        best
    }
}

/// Walks a focus controller's (`mgr == false`) or a sibling focus
/// manager's tree for what is under the cursor; their layouts differ by a
/// few offsets.
#[allow(clippy::too_many_arguments)]
unsafe fn walk_focus(
    base: usize,
    mgr: bool,
    root: u64,
    node: u64,
    px: f32,
    py: f32,
    depth: usize,
    best: &mut Option<(f32, Hover)>,
) {
    let (children_at, count_at, list_at, focusable) = if mgr {
        (0x58, 0x60, 0x198, base + FWUI_IS_FOCUSABLE_2)
    } else {
        (0x60, 0x68, 0x1a8, base + FWUI_IS_FOCUSABLE_1)
    };
    // SAFETY: live focus nodes (checked as they are reached); prologues checked.
    unsafe {
        if depth > 6 || !focus_input_active(node) {
            return;
        }
        let focusable: unsafe extern "C" fn(u64) -> u8 = std::mem::transmute(focusable);
        let count = ((node + count_at) as *const u16).read_unaligned() as usize;
        let children = ((node + children_at) as *const u64).read_unaligned();
        if (1..=256).contains(&count) && ptr_ok(children) {
            for i in 0..count {
                let child = ((children + (i * 8) as u64) as *const u64).read_unaligned();
                if !focus_input_active(child) {
                    continue;
                }
                let Some(w) = widget_from_holder(((child + 0x30) as *const u64).read_unaligned())
                else {
                    continue;
                };
                if !widget_visible(w) {
                    continue;
                }
                let sub = ((child + count_at) as *const u16).read_unaligned();
                if sub > 0 {
                    walk_focus(base, mgr, root, child, px, py, depth + 1, best);
                }
                if focusable(child) == 0 {
                    continue;
                }
                if ((child + list_at) as *const u32).read_unaligned() != 0 {
                    let clip = widget_bounds(base, w);
                    if let Some((id0, area)) = hovered_list_item(base, w, px, py, 0, clip) {
                        consider(
                            best,
                            area,
                            Hover::ListItem {
                                mgr,
                                root,
                                list: child,
                                list_widget: w,
                                id0,
                            },
                        );
                    }
                } else if sub == 0
                    && let Some(bounds) = widget_bounds(base, w)
                    && let Some(area) = rect_area_at(bounds, px, py)
                {
                    consider(
                        best,
                        area,
                        Hover::Widget {
                            mgr,
                            root,
                            widget: w,
                        },
                    );
                }
            }
        } else if ((node + list_at) as *const u32).read_unaligned() != 0
            && focusable(node) != 0
            && let Some(w) = widget_from_holder(((node + 0x30) as *const u64).read_unaligned())
            && let Some((id0, area)) = hovered_list_item(base, w, px, py, 0, widget_bounds(base, w))
        {
            consider(
                best,
                area,
                Hover::ListItem {
                    mgr,
                    root,
                    list: node,
                    list_widget: w,
                    id0,
                },
            );
        }
    }
}

/// The title's screens take their focus (`0x1422bf310`, `ecx` the count,
/// `rdx` the screens): first, what the cursor moved onto is selected.
unsafe extern "C" fn ui_screens_before(regs: *mut Regs) {
    if ui_mode() != UiMode::Menu {
        return;
    }
    let Some([nx, ny]) = mm::take_hover_if_moved() else {
        return;
    };
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &*regs };
    let count = regs.rcx as u32 as usize;
    let screens = regs.rdx;
    if base == 0 || !(1..=64).contains(&count) || !ptr_ok(screens) {
        return;
    }
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the screens' live focus objects, checked as read; every
        // function called had its prologue checked at install.
        unsafe {
            let mut best = None;
            for i in 0..count {
                let wrapper = ((screens + (i * 8) as u64) as *const u64).read_unaligned();
                if !ptr_ok(wrapper) {
                    continue;
                }
                let kind = ((wrapper + 8) as *const u8).read();
                let obj = (wrapper as *const u64).read_unaligned();
                if kind > 1 || !focus_input_active(obj) {
                    continue;
                }
                let Some(root_w) =
                    widget_from_holder(((obj + 0x30) as *const u64).read_unaligned())
                else {
                    continue;
                };
                if !widget_visible(root_w) {
                    continue;
                }
                let (px, py) = match widget_bounds(base, top_root_widget(root_w)) {
                    Some([rx, ry, rw, rh]) => (rx + nx * rw, ry + ny * rh),
                    None => (nx, ny),
                };
                walk_focus(base, kind == 1, obj, obj, px, py, 0, &mut best);
            }
            let Some((_, hover)) = best else { return };
            let set_target = |mgr: bool, root: u64, widget: u64| {
                let (at, how) = if mgr {
                    (FWUI_MGR_SET_TARGET, 2)
                } else {
                    (FWUI_CTRL_SET_TARGET, 3)
                };
                let f: unsafe extern "C" fn(u64, *const HitTarget, u32) =
                    std::mem::transmute(base + at);
                let target = HitTarget::widget(widget);
                f(root, &target, how);
            };
            match hover {
                Hover::Widget { mgr, root, widget } => set_target(mgr, root, widget),
                Hover::ListItem {
                    mgr,
                    root,
                    list,
                    list_widget,
                    id0,
                } => {
                    if list != root {
                        set_target(mgr, root, list_widget);
                    }
                    let (current, wanted, how, process) = if mgr {
                        (0x190, 0x178, 2, FWUI_MGR_PROCESS_FOCUS)
                    } else {
                        (0x19c, 0x180, 3, FWUI_CTRL_PROCESS_FOCUS)
                    };
                    if ((list + current) as *const i32).read_unaligned() != id0 {
                        ((list + wanted) as *mut u32).write_unaligned(id0 as u32);
                        ((list + wanted + 4) as *mut u32).write_unaligned(u32::MAX);
                        let f: unsafe extern "C" fn(u64, u32, u8) =
                            std::mem::transmute(base + process);
                        f(list, how, 1);
                    }
                }
            }
        }
    });
}

/// The map's and the menus' hooks, after the look's.
///
/// # Safety
/// As [`install`].
unsafe fn install_menus(base: usize) {
    MENUS_ON.store(true, Ordering::Release);
    let same = |rva: usize, bytes: &[u8]| image_bytes(base, rva, bytes.len()) == bytes;
    // SAFETY (each hook below): the image of the supported build before the title
    // runs; each entry's prologue (or call site's target) is compared first.
    match unsafe {
        callhook::hook_entry(
            base + MAP_UPDATE_ENTRY,
            &MAP_UPDATE_PROLOGUE,
            map_update_entered,
        )
    } {
        Ok(()) => {
            let bind = unsafe {
                callhook::hook_entry(base + MAP_BIND_INPUT, &MAP_BIND_PROLOGUE, map_bind_entered)
            };
            let unbind = if same(MAP_UNBIND_INPUT, &MAP_UNBIND_CHECK) {
                unsafe {
                    callhook::hook_entry(base + MAP_UNBIND_INPUT, &MAP_UNBIND_PROLOGUE, map_unbound)
                }
            } else {
                Ok(())
            };
            let dtor = unsafe {
                callhook::hook_entry(base + MAP_DTOR_ENTRY, &MAP_DTOR_PROLOGUE, map_unbound)
            };
            if let Err(e) = bind.and(unbind).and(dtor) {
                tracing::warn!(
                    "menu mouse: a map hook is not in ({e}); the map may keep the mouse a moment longer"
                );
            }
            MAP_HOOKED.store(true, Ordering::Release);
        }
        Err(e) => tracing::warn!("menu mouse: no map (its update is not the code expected: {e})"),
    }
    if MAP_HOOKED.load(Ordering::Relaxed)
        && same(MAP_ADD_TARGET_DELTA, &MAP_ADD_TARGET_DELTA_PROLOGUE)
    {
        match callhook::after_stub(map_cam_returned) {
            Ok(stub) => {
                MAP_CAM_AFTER.store(stub, Ordering::Relaxed);
                match unsafe {
                    callhook::redirect_call(
                        base + MAP_GET_CAM_SITE,
                        base + MAP_GET_CAM_TARGET,
                        map_get_cam_before,
                    )
                } {
                    Ok(()) => {
                        MAP_ZOOM_HOOKED.store(
                            same(MAP_ZOOM_STEP_PIVOT, &MAP_ZOOM_STEP_PIVOT_PROLOGUE),
                            Ordering::Release,
                        );
                        MAP_RAYCAST_OK.store(
                            same(MAP_SCREEN_NORM_TO_WORLD, &MAP_SCREEN_NORM_TO_WORLD_PROLOGUE),
                            Ordering::Release,
                        );
                        let helpers = same(MAP_SET_INTERIOR_MODE, &MAP_SET_INTERIOR_MODE_PROLOGUE)
                            && same(MAP_ON_DRAG_POST, &MAP_ON_DRAG_POST_PROLOGUE)
                            && same(MAP_SET_CURSOR_NORM, &MAP_SET_CURSOR_NORM_PROLOGUE)
                            && same(MAP_INIT_CURSOR, &MAP_INIT_CURSOR_PROLOGUE)
                            && same(MAP_SET_CURSOR_ACTIVE, &MAP_SET_CURSOR_ACTIVE_PROLOGUE)
                            && same(MAP_MARK_PANNED, &MAP_MARK_PANNED_PROLOGUE)
                            && same(MAP_MGR_RESET_IDLE, &MAP_MGR_RESET_IDLE_PROLOGUE);
                        MAP_HELPERS_OK.store(helpers, Ordering::Release);
                        if helpers
                            && let Err(e) = unsafe {
                                callhook::redirect_call(
                                    base + MAP_CENTER_CURSOR_SITE,
                                    base + MAP_SET_CURSOR_NORM,
                                    map_center_cursor_before,
                                )
                            }
                        {
                            tracing::warn!(
                                "menu mouse: the map's cursor re-centring is not hooked ({e})"
                            );
                        }
                        tracing::info!(
                            zoom = map_zoom_hooked(),
                            raycast = MAP_RAYCAST_OK.load(Ordering::Relaxed),
                            helpers,
                            "menu mouse: map cursor, drag and wheel zoom hooked"
                        );
                    }
                    Err(e) => tracing::warn!(
                        "menu mouse: no map drag (its call is not the code expected: {e})"
                    ),
                }
            }
            Err(e) => tracing::warn!("menu mouse: no map drag (no return stub: {e})"),
        }
    }
    let fwui = same(FWUI_GET_BOUNDS, &FWUI_GET_BOUNDS_PROLOGUE)
        && same(FWUI_IS_FOCUSABLE_1, &FWUI_IS_FOCUSABLE_1_PROLOGUE)
        && same(FWUI_IS_FOCUSABLE_2, &FWUI_IS_FOCUSABLE_2_PROLOGUE)
        && same(FWUI_DYN_LIST_WIDGET, &FWUI_DYN_LIST_WIDGET_PROLOGUE)
        && same(FWUI_LIST_ITEM_ID0, &FWUI_LIST_ITEM_ID0_PROLOGUE)
        && same(FWUI_CTRL_PROCESS_FOCUS, &FWUI_CTRL_PROCESS_FOCUS_PROLOGUE)
        && same(FWUI_CTRL_SET_TARGET, &FWUI_CTRL_SET_TARGET_PROLOGUE)
        && same(FWUI_MGR_PROCESS_FOCUS, &FWUI_MGR_PROCESS_FOCUS_PROLOGUE)
        && same(FWUI_MGR_SET_TARGET, &FWUI_MGR_SET_TARGET_PROLOGUE);
    if !fwui {
        tracing::warn!("menu mouse: no hover-to-select (the menus' code is not as expected)");
    } else {
        match unsafe {
            callhook::hook_entry(
                base + UI_SCREENS_LOOP,
                &UI_SCREENS_LOOP_PROLOGUE,
                ui_screens_before,
            )
        } {
            Ok(()) => tracing::info!("menu mouse: hover-to-select on the title's menus hooked"),
            Err(e) => tracing::warn!("menu mouse: no hover-to-select ({e})"),
        }
    }
}

// Mouse port from VGLALALA/vodka-rdna v1.2.1 (Darner), GPL-3.0. Adapted for larp-amd 4.6.1.

// Observe active right-stick controls only. No keyboard subscription or remapping.
mod minigame {
    use super::{AtomicBool, BASE, Ordering, Regs, bytes, callhook, mnk, ptr_ok};
    use std::sync::{LazyLock, Mutex};
    const INPUT_UPDATE: usize = 0x0223_2ff0;
    const INPUT_UPDATE_PROLOGUE: [u8; 6] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x48];
    const LOCK_FN: usize = 0x0000_4b40;
    const LOCK_FN_PROLOGUE: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57];

    const UNLOCK_FN: usize = 0x04d9_dab0;
    const UNLOCK_FN_PROLOGUE: [u8; 6] = [0x48, 0x8b, 0x01, 0xff, 0x49, 0x10];
    const SYSTEM_LOCK: usize = 0x0ab7_7b98;
    const CONTROLS_COUNT: usize = 0x0ab7_7bd4;
    const CONTROL_SIZE: usize = 0x160;
    /// Offset of the per-frame control state flags byte inside each `0x160`-byte control entry.
    /// Bit 1 (`0x02`) is set by `0x1401d66b0` (`or byte [rcx+0x158], 2`) when enabled and cleared
    /// by `0x1401d6790` (`and byte [rcx+0x158], 0xfd`) when disabled (e.g. `DISABLE_CONTROL_ACTION`).
    const CONTROL_FLAGS_OFFSET: u64 = 0x158;
    const CONTROL_ENABLED_BIT: u8 = 0x02;
    const SOURCES_CAP: usize = 0x0ab7_7e80;
    const RIGHT_X: u32 = 0x3012;
    const RIGHT_Y: u32 = 0x3013;
    /// Minigame right-stick actions that require a steady positional 360-degree stick
    /// (dual-stick and single-stick lockpicking, car slimjim/hotwire, safe cracking,
    /// fishing reel, rotate-right-stick minigames).
    const MINIGAME_RIGHT_STICK_HASHES: &[u32] = &[
        joaat("INPUT_LOCKPICK_RIGHT_LR"),
        joaat("INPUT_LOCKPICK_RIGHT_UD"),
        joaat("INPUT_LOCKPICK_LR"),
        joaat("INPUT_LOCKPICK_UD"),
        joaat("INPUT_LOCKPICK_X"),
        joaat("INPUT_LOCKPICK_Y"),
        joaat("INPUT_LOCKPICK_AXIS_X"),
        joaat("INPUT_LOCKPICK_AXIS_Y"),
        joaat("INPUT_LOCKPICK_ROTATE_X"),
        joaat("INPUT_LOCKPICK_ROTATE_Y"),
        joaat("INPUT_SLIMJIM_LR"),
        joaat("INPUT_SLIMJIM_UD"),
        joaat("INPUT_SLIMJIM_RIGHT_LR"),
        joaat("INPUT_SLIMJIM_RIGHT_UD"),
        joaat("INPUT_SLIMJIM_X"),
        joaat("INPUT_SLIMJIM_Y"),
        joaat("INPUT_VEH_LOCKPICK_LR"),
        joaat("INPUT_VEH_LOCKPICK_UD"),
        joaat("INPUT_VEH_LOCKPICK_RIGHT_LR"),
        joaat("INPUT_VEH_LOCKPICK_RIGHT_UD"),
        joaat("INPUT_VEH_SLIMJIM_LR"),
        joaat("INPUT_VEH_SLIMJIM_UD"),
        joaat("INPUT_VEH_HOTWIRE_LR"),
        joaat("INPUT_VEH_HOTWIRE_UD"),
        joaat("INPUT_VEH_HOTWIRE_RIGHT_LR"),
        joaat("INPUT_VEH_HOTWIRE_RIGHT_UD"),
        joaat("INPUT_VEHICLE_LOCKPICK_LR"),
        joaat("INPUT_VEHICLE_LOCKPICK_UD"),
        joaat("INPUT_CARJACK_LR"),
        joaat("INPUT_CARJACK_UD"),
        joaat("INPUT_HIJACK_LR"),
        joaat("INPUT_HIJACK_UD"),
        joaat("INPUT_DOOR_LOCKPICK_LR"),
        joaat("INPUT_DOOR_LOCKPICK_UD"),
        joaat("INPUT_HOTWIRE_RIGHT_LR"),
        joaat("INPUT_HOTWIRE_RIGHT_UD"),
        joaat("INPUT_HOTWIRE_LR"),
        joaat("INPUT_HOTWIRE_UD"),
        joaat("INPUT_SAFE_CRACK_LR"),
        joaat("INPUT_SAFE_CRACK_UD"),
        joaat("INPUT_SAFE_DIAL_LR"),
        joaat("INPUT_SAFE_DIAL_UD"),
        joaat("INPUT_MINIGAME_FISHING_RIGHT_AXIS_X"),
        joaat("INPUT_MINIGAME_FISHING_RIGHT_AXIS_Y"),
        joaat("INPUT_MINIGAME_ROTATE_RIGHT_STICK_X"),
        joaat("INPUT_MINIGAME_ROTATE_RIGHT_STICK_Y"),
        joaat("INPUT_MINIGAME_RIGHT_AXIS_X"),
        joaat("INPUT_MINIGAME_RIGHT_AXIS_Y"),
        joaat("INPUT_MINIGAME_RIGHT_LR"),
        joaat("INPUT_MINIGAME_RIGHT_UD"),
        joaat("INPUT_MINIGAME_RIGHT_STICK_X"),
        joaat("INPUT_MINIGAME_RIGHT_STICK_Y"),
        joaat("INPUT_MINIGAME_RIGHT_X"),
        joaat("INPUT_MINIGAME_RIGHT_Y"),
        joaat("INPUT_MINIGAME_STICK_LR"),
        joaat("INPUT_MINIGAME_STICK_UD"),
    ];

    /// Normal world camera-look right-stick actions. When NONE of these are enabled
    /// (`mapping + 0x41 == 1` AND `[control + 0x158] & 2 != 0`) while another right-stick
    /// control IS enabled, the game has suppressed camera look (e.g. via `DISABLE_CONTROL_ACTION`
    /// in clone-car-key / slimjim / single-stick minigames) and handed the right stick to a
    /// minigame, so mouse routes automatically to the positional 360° right stick without holding Alt.
    /// Frontend menus and the weapon wheel are already gated separately in `mnk.rs`.
    const CAMERA_LOOK_RIGHT_STICK_HASHES: &[u32] = &[
        joaat("INPUT_LOOK_LR"),
        joaat("INPUT_LOOK_UD"),
        joaat("INPUT_LOOK_UP_ONLY"),
        joaat("INPUT_LOOK_DOWN_ONLY"),
        joaat("INPUT_LOOK_LEFT_ONLY"),
        joaat("INPUT_LOOK_RIGHT_ONLY"),
        joaat("INPUT_VEH_LOOK_LR"),
        joaat("INPUT_VEH_LOOK_UD"),
        joaat("INPUT_VEH_GUN_LR"),
        joaat("INPUT_VEH_GUN_UD"),
        joaat("INPUT_VEH_TURRET_LR"),
        joaat("INPUT_VEH_TURRET_UD"),
        joaat("INPUT_VEH_SUB_TURN_LR"),
        joaat("INPUT_VEH_SUB_PITCH_UD"),
        joaat("INPUT_AIM_LOOK_LR"),
        joaat("INPUT_AIM_LOOK_UD"),
    ];
    /// Rockstar Jenkins one-at-a-time hash (ASCII-lowercased).
    pub const fn joaat(name: &str) -> u32 {
        let bytes = name.as_bytes();
        let mut h: u32 = 0;
        let mut i = 0;
        while i < bytes.len() {
            let mut b = bytes[i];
            if b >= b'A' && b <= b'Z' {
                b += 32;
            }
            h = h.wrapping_add(b as u32);
            h = h.wrapping_add(h << 10);
            h ^= h >> 6;
            i += 1;
        }
        h = h.wrapping_add(h << 3);
        h ^= h >> 11;
        h.wrapping_add(h << 15)
    }

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    #[derive(Default)]
    struct EngineState {
        controls_len: usize,
        table: u64,
        minigame_ctls: Vec<u16>,
        camera_look_ctls: Vec<u16>,
    }
    static STATE: LazyLock<Mutex<EngineState>> =
        LazyLock::new(|| Mutex::new(EngineState::default()));
    pub(super) fn active() -> bool {
        ACTIVE.load(Ordering::Acquire)
    }
    pub(super) unsafe fn install(base: usize) {
        if bytes(base, LOCK_FN, LOCK_FN_PROLOGUE.len()) != LOCK_FN_PROLOGUE
            || bytes(base, UNLOCK_FN, UNLOCK_FN_PROLOGUE.len()) != UNLOCK_FN_PROLOGUE
        {
            tracing::warn!("mouse: minigame context unavailable, use Alt");
            return;
        }
        // SAFETY: the caller checked the image digest, and hook_entry checks the entry.
        match unsafe {
            callhook::hook_entry(base + INPUT_UPDATE, &INPUT_UPDATE_PROLOGUE, input_update)
        } {
            Ok(()) => tracing::info!("mouse: minigame input detection installed"),
            Err(e) => tracing::warn!("mouse: minigame detector unavailable: {e}"),
        }
    }
    unsafe extern "C" fn input_update(_regs: *mut Regs) {
        let base = BASE.load(Ordering::Acquire);
        if base == 0 || !mnk::mouse_captured() {
            ACTIVE.store(false, Ordering::Release);
            return;
        }
        // SAFETY: the title's input thread runs this callback, and the verified
        // title lock protects both tables. Always release it, even on unwind.
        unsafe {
            let lock: extern "win64" fn(usize) = std::mem::transmute(base + LOCK_FN);
            let unlock: extern "win64" fn(usize) = std::mem::transmute(base + UNLOCK_FN);
            lock(base + SYSTEM_LOCK);
            let active = std::panic::catch_unwind(|| {
                let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                update_control_indices(base as u64, &mut st);
                scan_minigame_active(base as u64, &st.minigame_ctls, &st.camera_look_ctls).0
            })
            .unwrap_or(false);
            unlock(base + SYSTEM_LOCK);
            if ACTIVE.swap(active, Ordering::Release) != active {
                tracing::info!(active, "mouse: right-stick interaction");
            }
        }
    }
    unsafe fn controls_header(base: u64) -> Option<(usize, u64)> {
        let hdr = (base as usize + CONTROLS_COUNT) as *const u8;
        let count = unsafe { hdr.cast::<u32>().read_unaligned() } as usize;
        let cptr = unsafe { hdr.add(4).cast::<u64>().read_unaligned() };
        if count == 0 || count >= 100_000 || !ptr_ok(cptr) {
            return None;
        }
        Some((count, cptr))
    }

    unsafe fn control_hash(cptr: u64, idx: usize) -> u32 {
        unsafe { ((cptr + (idx * CONTROL_SIZE) as u64 + 0x128) as *const u32).read_unaligned() }
    }

    unsafe fn control_enabled(cptr: u64, count: usize, ctl: u16) -> bool {
        if cptr == 0 || usize::from(ctl) >= count {
            return true;
        }
        let flags = unsafe {
            ((cptr + (usize::from(ctl) * CONTROL_SIZE) as u64 + CONTROL_FLAGS_OFFSET) as *const u8)
                .read()
        };
        (flags & CONTROL_ENABLED_BIT) != 0
    }

    /// Refreshes the cached minigame right-stick control indices
    /// whenever the controls array length changes (normally runs once at startup).
    unsafe fn update_control_indices(base: u64, st: &mut EngineState) {
        let Some((count, cptr)) = (unsafe { controls_header(base) }) else {
            return;
        };
        if st.controls_len == count && st.table == cptr {
            return;
        }
        st.controls_len = count;
        st.minigame_ctls.clear();
        st.camera_look_ctls.clear();
        st.table = cptr;
        for i in 0..count {
            let h = unsafe { control_hash(cptr, i) };
            if MINIGAME_RIGHT_STICK_HASHES.contains(&h)
                && let Ok(idx) = u16::try_from(i)
            {
                st.minigame_ctls.push(idx);
            }
            if CAMERA_LOOK_RIGHT_STICK_HASHES.contains(&h)
                && let Ok(idx) = u16::try_from(i)
            {
                st.camera_look_ctls.push(idx);
            }
        }
    }

    /// Read-only check: returns `(true, Some(ctl))` when either:
    /// 1. Any active mapping (`+0x41 == 1`) under `RIGHT_X` (`0x3012`) or `RIGHT_Y` (`0x3013`)
    ///    belongs to `minigame_ctls`, OR
    /// 2. At least one right-stick mapping is active while NO normal camera/look/frontend
    ///    mapping (`camera_look_ctls`) is active — catching single-right-stick minigames
    ///    (e.g. car door slimjim/lockpick) even when their `INPUT_*` name is unknown.
    ///
    /// Split into a pure slice/pointer helper [`scan_minigame_active_in_map`] so unit tests
    /// can validate the exact source-map and mapping offsets against a synthetic arena.
    unsafe fn scan_minigame_active(
        base: u64,
        minigame_ctls: &[u16],
        camera_look_ctls: &[u16],
    ) -> (bool, Option<u16>) {
        if minigame_ctls.is_empty() && camera_look_ctls.is_empty() {
            return (false, None);
        }
        let (controls_count, controls_ptr) = unsafe { controls_header(base) }.unwrap_or((0, 0));
        let hdr = (base as usize + SOURCES_CAP) as *const u8;
        let groups = (unsafe { hdr.cast::<u32>().read_unaligned() } & 0x0fff_ffff) as usize;
        let gptr = unsafe { hdr.add(8).cast::<u64>().read_unaligned() };
        unsafe {
            scan_minigame_active_in_map(
                groups,
                gptr,
                controls_count,
                controls_ptr,
                minigame_ctls,
                camera_look_ctls,
            )
        }
    }

    unsafe fn scan_minigame_active_in_map(
        groups: usize,
        gptr: u64,
        controls_count: usize,
        controls_ptr: u64,
        minigame_ctls: &[u16],
        camera_look_ctls: &[u16],
    ) -> (bool, Option<u16>) {
        if groups == 0
            || groups >= 4096
            || !ptr_ok(gptr)
            || (minigame_ctls.is_empty() && camera_look_ctls.is_empty())
        {
            return (false, None);
        }
        let mut any_camera_look = false;
        let mut first_active_non_camera: Option<u16> = None;
        for g in 0..groups {
            let blk = gptr + (g * 0x790) as u64;
            for j in 0..16u64 {
                let ctrl = unsafe { ((blk + j) as *const u8).read() };
                if ctrl >= 0x80 {
                    continue;
                }
                let rec = blk + 0x10 + j * 0x78;
                let key = unsafe { (rec as *const u32).read_unaligned() };
                if key != RIGHT_X && key != RIGHT_Y {
                    continue;
                }
                for (cnt_off, ptr_off) in [(0x0cu64, 0x10u64), (0x1cu64, 0x20u64)] {
                    let n = unsafe { ((rec + cnt_off) as *const u32).read_unaligned() } as usize;
                    let p = unsafe { ((rec + ptr_off) as *const u64).read_unaligned() };
                    if n == 0 || n > 256 || !ptr_ok(p) {
                        continue;
                    }
                    for q in 0..n {
                        let m = unsafe { ((p + (q * 8) as u64) as *const u64).read_unaligned() };
                        if !ptr_ok(m) {
                            continue;
                        }
                        let ctl = unsafe { ((m + 0x18) as *const u16).read_unaligned() };
                        let active = unsafe { ((m + 0x41) as *const u8).read() };
                        if active != 1 {
                            continue;
                        }
                        if !unsafe { control_enabled(controls_ptr, controls_count, ctl) } {
                            continue;
                        }
                        if minigame_ctls.contains(&ctl) {
                            return (true, Some(ctl));
                        }
                        if camera_look_ctls.contains(&ctl) {
                            any_camera_look = true;
                        } else if first_active_non_camera.is_none() {
                            first_active_non_camera = Some(ctl);
                        }
                    }
                }
            }
        }
        if !camera_look_ctls.is_empty() && !any_camera_look && first_active_non_camera.is_some() {
            return (true, first_active_non_camera);
        }
        (false, None)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn active_context_reader_detects_lockpick_mapping() {
            #[repr(C, align(8))]
            struct FakeMapping {
                bytes: [u8; 0x60],
            }
            #[repr(C, align(8))]
            struct FakeGroup {
                bytes: [u8; 0x790],
            }

            let mut mapping = FakeMapping { bytes: [0; 0x60] };
            let lockpick_ctl: u16 = 0x003d;
            mapping.bytes[0x18..0x1a].copy_from_slice(&lockpick_ctl.to_le_bytes());
            mapping.bytes[0x41] = 0; // initially inactive

            let list_entries: [u64; 1] = [std::ptr::addr_of!(mapping) as u64];

            let mut group = FakeGroup {
                bytes: [0xff; 0x790],
            };
            // Slot 2 occupied (< 0x80) with key = RIGHT_X (0x3012), list A pointing at `list_entries`.
            group.bytes[2] = 0x01;
            let rec_off = 0x10 + 2 * 0x78;
            group.bytes[rec_off..rec_off + 4].copy_from_slice(&RIGHT_X.to_le_bytes());
            group.bytes[rec_off + 0x0c..rec_off + 0x10].copy_from_slice(&1u32.to_le_bytes());
            group.bytes[rec_off + 0x10..rec_off + 0x18]
                .copy_from_slice(&(list_entries.as_ptr() as u64).to_le_bytes());
            group.bytes[rec_off + 0x1c..rec_off + 0x20].copy_from_slice(&0u32.to_le_bytes());

            let gptr = std::ptr::addr_of!(group) as u64;
            let minigame_ctls = [lockpick_ctl, 0x01a5];
            let camera_ctls = [0x0007u16];

            // Inactive mapping -> false.
            assert!(
                !unsafe {
                    scan_minigame_active_in_map(1, gptr, 0, 0, &minigame_ctls, &camera_ctls)
                }
                .0
            );

            // Activate known minigame mapping (+0x41 = 1) -> detected immediately.
            mapping.bytes[0x41] = 1;
            assert_eq!(
                unsafe { scan_minigame_active_in_map(1, gptr, 0, 0, &minigame_ctls, &camera_ctls) },
                (true, Some(lockpick_ctl))
            );

            // Normal camera look control active -> false (normal gameplay).
            let camera_ctl: u16 = 0x0007;
            mapping.bytes[0x18..0x1a].copy_from_slice(&camera_ctl.to_le_bytes());
            assert!(
                !unsafe {
                    scan_minigame_active_in_map(1, gptr, 0, 0, &minigame_ctls, &camera_ctls)
                }
                .0
            );

            // Unknown single-stick minigame active while camera look is inactive -> detected!
            let single_stick_ctl: u16 = 0x02bb;
            mapping.bytes[0x18..0x1a].copy_from_slice(&single_stick_ctl.to_le_bytes());
            assert_eq!(
                unsafe { scan_minigame_active_in_map(1, gptr, 0, 0, &minigame_ctls, &camera_ctls) },
                (true, Some(single_stick_ctl))
            );

            // Camera look mapping stays active (+0x41 == 1), but script disables it via
            // `DISABLE_CONTROL_ACTION` (clearing bit 1 of `[control + 0x158]`) while a
            // script right-stick control remains enabled -> detected immediately!
            #[derive(Clone)]
            #[repr(C, align(8))]
            struct FakeControl {
                bytes: [u8; CONTROL_SIZE],
            }
            let mut controls = vec![
                FakeControl {
                    bytes: [0; CONTROL_SIZE]
                };
                16
            ];
            let cam_ctl: u16 = 3;
            let script_rs_ctl: u16 = 5;
            controls[usize::from(cam_ctl)].bytes[CONTROL_FLAGS_OFFSET as usize] =
                CONTROL_ENABLED_BIT;
            controls[usize::from(script_rs_ctl)].bytes[CONTROL_FLAGS_OFFSET as usize] =
                CONTROL_ENABLED_BIT;

            let mut cam_map = FakeMapping { bytes: [0; 0x60] };
            cam_map.bytes[0x18..0x1a].copy_from_slice(&cam_ctl.to_le_bytes());
            cam_map.bytes[0x41] = 1;
            let mut script_map = FakeMapping { bytes: [0; 0x60] };
            script_map.bytes[0x18..0x1a].copy_from_slice(&script_rs_ctl.to_le_bytes());
            script_map.bytes[0x41] = 1;

            let both_entries: [u64; 2] = [
                std::ptr::addr_of!(cam_map) as u64,
                std::ptr::addr_of!(script_map) as u64,
            ];
            group.bytes[rec_off + 0x0c..rec_off + 0x10].copy_from_slice(&2u32.to_le_bytes());
            group.bytes[rec_off + 0x10..rec_off + 0x18]
                .copy_from_slice(&(both_entries.as_ptr() as u64).to_le_bytes());

            let cptr = controls.as_ptr() as u64;
            // Both enabled -> normal camera look (not minigame).
            assert!(
                !unsafe {
                    scan_minigame_active_in_map(
                        1,
                        gptr,
                        controls.len(),
                        cptr,
                        &minigame_ctls,
                        &[cam_ctl],
                    )
                }
                .0
            );
            // Script disables camera look (`[control + 0x158] &= ~2`) -> minigame activates immediately!
            controls[usize::from(cam_ctl)].bytes[CONTROL_FLAGS_OFFSET as usize] = 0;
            assert_eq!(
                unsafe {
                    scan_minigame_active_in_map(
                        1,
                        gptr,
                        controls.len(),
                        cptr,
                        &minigame_ctls,
                        &[cam_ctl],
                    )
                },
                (true, Some(script_rs_ctl))
            );
        }
    }
}
