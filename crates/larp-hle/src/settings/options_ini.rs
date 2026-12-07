//! The launcher's `options.ini` (`LARP_OPTIONS_INI`, which the launcher's
//! script sets to it): its `key = value` lines read for the menu's launcher
//! page, and a value the menu changes written into its line, the rest of
//! the file (its comments) kept. The launcher reads it at the next start.

use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    std::env::var_os("LARP_OPTIONS_INI").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

/// A line's key and value, if it is a `key = value` line.
fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.split([';', '#']).next().unwrap_or("").trim();
    let (key, value) = t.split_once('=')?;
    Some((key.trim(), value.trim()))
}

/// The file's keys and values (none without the file).
pub(super) fn read() -> Vec<(String, String)> {
    let Some(path) = path() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&path) else { return Vec::new() };
    text.trim_start_matches('\u{FEFF}')
        .lines()
        .filter_map(entry)
        .map(|(k, v)| (k.to_ascii_lowercase(), v.to_owned()))
        .collect()
}

/// `key = value` in place of the key's line, or at the end of the file.
pub(super) fn set(key: &str, value: &str) -> Result<PathBuf, String> {
    let path = path().ok_or("no options.ini named (LARP_OPTIONS_INI: the game was not started by the launcher)")?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let crlf = text.contains("\r\n");
    let mut lines: Vec<String> = text.trim_start_matches('\u{FEFF}').lines().map(str::to_owned).collect();
    let line = format!("{key} = {value}");
    match lines.iter().rposition(|l| entry(l).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key))) {
        Some(i) => lines[i] = line,
        None => lines.push(line),
    }
    let mut out = lines.join(if crlf { "\r\n" } else { "\n" });
    out.push_str(if crlf { "\r\n" } else { "\n" });
    std::fs::write(&path, out).map_err(|e| format!("{} not written ({e})", path.display()))?;
    Ok(path)
}
