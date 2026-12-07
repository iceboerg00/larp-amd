//! The ported part of cnf-extras' proven switch set, on by default for `larp run`.
//!
//! [`apply`] is the first thing `main` does: before the logger, the profiler
//! hook and the command line are touched, and before any thread of ours
//! exists. Every switch below is read lazily (a `OnceLock` or a function
//! called once the title is being prepared), never before `main`: there is
//! no pre-`main` initialiser in the program (no `ctor`, no `.CRT$XCU` entry
//! of ours; the C++ shim reads no environment), and clap takes none of them
//! from the environment. So setting a variable here is exactly the same as
//! the user having set it before starting the program.
//!
//! For each name of [`DEFAULTS`] that is NOT set, it is set to the value.
//! A name the user set, to anything (`0`, `off`, empty included), is left as
//! the user set it, with one exception that changes no behaviour: for the
//! names in [`QUIET_OFF`], whose parsers take `0` or `off` as off but say a
//! warning for it, a value of `0` or `off` removes the variable instead
//! (unset is off for each of them, silently). Every other name's parser
//! takes `0` as off as it stands.
//!
//! `LARP_DEFAULTS=off` (or `0`): nothing is set or removed (upstream behaviour unless
//! switches are set by hand). Unset, `report` or anything else: the defaults
//! apply. Either way one line says which names were defaulted and which were
//! left as the user set them. Only for the `run` subcommand: the offline
//! commands (`translate` among them, whose output `LARP_INTERP_HIGH_HALF`
//! and `LARP_MESH_EXACT` change) see the environment as given.

/// The switches of cnf-extras ported so far (its hang and crash guards, then
/// its buffer-ahead group), at the values its best flight used. The rest of its proven set
/// is not in this tree yet, and its audio defaults are left out for good:
/// here `LARP_AUDIO_BUFFER_MS` and `LARP_XMA_HOLD_MS` are milliseconds, with
/// defaults of their own. Names without the `LARP_` prefix.
const DEFAULTS: &[(&str, &str)] = &[
    ("VIEW_FINISH_GUARD", "1"),
    ("RECSET_GUARD", "1"),
    ("CARD_WAIT", "1"),
    ("HOOK_CATCH", "1"),
    ("FEED_ON_STALL", "1"),
    // Stage 2: small card copies made ahead and cut from standing heaps.
    ("COPY_SLABS", "verify"),
    ("HEAP_AHEAD", "1"),
    ("BUFFER_AHEAD", "1"),
    ("ONE_MAKER", "1"),
    // A submission's lists sent to the card in groups as each is prepared.
    ("SEND_AS_PREPARED", "1"),
    // The recording side's own fast cores, as cnf-extras' best flight ran it:
    // the core reserve only (its priority part left out), job pools widened.
    // Binds nothing on a processor whose cores are all of one kind.
    ("RECORD_SIDE", "1"),
    ("RECORD_SIDE_PARTS", "reserve"),
    ("RECORD_SIDE_POOLS", "wide"),
];

/// Names whose parser takes `0` or `off` as off with a warning ("none of
/// report and 1; off"): a user's `0`/`off` is removed so the switch is
/// unset, which each parser takes as off without one.
const QUIET_OFF: &[&str] = &["VIEW_FINISH_GUARD", "CARD_WAIT", "SEND_AS_PREPARED", "RECORD_SIDE"];
/// What [`apply`] did, said by [`say`] once the logger is up.
pub struct Applied {
    line: Option<String>,
}

/// Whether the command line asks for the `run` subcommand (the first
/// argument that is not an option; the front end has no global options
/// taking a value).
fn is_run() -> bool {
    std::env::args_os().skip(1).find(|a| !a.to_string_lossy().starts_with('-')).is_some_and(|a| a == "run")
}

/// Sets the defaults. Call first in `main`, while the process has no thread
/// of ours (see the module's text).
pub fn apply() -> Applied {
    if !is_run() {
        return Applied { line: None };
    }
    let off = std::env::var("LARP_DEFAULTS")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "0"));
    let (mut defaulted, mut kept, mut cleared) = (Vec::new(), Vec::new(), Vec::new());
    for &(name, value) in DEFAULTS {
        let var = format!("LARP_{name}");
        match std::env::var_os(&var) {
            None if off => {}
            None => {
                // SAFETY: no other thread of this program exists yet (first
                // call of `main`, before the logger, the profiler hook and any
                // spawn); on Windows the variable lives in the process block,
                // which the system locks for each call.
                unsafe { std::env::set_var(&var, value) };
                defaulted.push(format!("{name}={value}"));
            }
            Some(v) => {
                let text = v.to_string_lossy().into_owned();
                let low = text.trim().to_ascii_lowercase();
                if !off && QUIET_OFF.contains(&name) && (low == "0" || low == "off") {
                    // SAFETY: as above.
                    unsafe { std::env::remove_var(&var) };
                    cleared.push(format!("{name}={text}"));
                } else {
                    kept.push(format!("{name}={text}"));
                }
            }
        }
    }
    let line = if off {
        format!(
            "defaults (LARP_DEFAULTS=off): none applied, nothing changed (upstream behaviour unless set by hand); of \
             the {} default names, set by the user: {}",
            DEFAULTS.len(),
            list(&kept)
        )
    } else {
        format!(
            "defaults (LARP_DEFAULTS={}): defaulted {} of {}: {}; left as the user set them: {}{}",
            std::env::var("LARP_DEFAULTS").map(|v| v.trim().to_owned()).unwrap_or_else(|_| "unset".into()),
            defaulted.len(),
            DEFAULTS.len(),
            list(&defaulted),
            list(&kept),
            if cleared.is_empty() { String::new() } else { format!("; set to 0/off by the user (unset, off): {}", list(&cleared)) }
        )
    };
    Applied { line: Some(line) }
}

fn list(names: &[String]) -> String {
    if names.is_empty() { "none".into() } else { names.join(" ") }
}

/// Says the one line (after `larp_core::logging::init`).
pub fn say(applied: &Applied) {
    if let Some(line) = &applied.line {
        tracing::info!("{line}");
    }
}
