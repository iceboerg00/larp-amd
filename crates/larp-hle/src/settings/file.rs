//! The settings file: an ini of `key = value` lines under `[section]`
//! headers, with `;` or `#` comments. Kept as its lines, so that a value
//! changed from the menu replaces its one line and every comment stays.

use larp_game::settings::{Page, SETTINGS, Setting, When};

pub(super) struct File {
    lines: Vec<String>,
}

/// One `key = value` line: its number (from 1), the key and the value,
/// trimmed, without an inline comment.
pub(super) struct Entry<'a> {
    pub(super) line: usize,
    pub(super) key: &'a str,
    pub(super) value: &'a str,
}

/// A line's key and value, if it is a `key = value` line.
fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    let value = value.split([';', '#']).next().unwrap_or("");
    Some((key.trim(), value.trim()))
}

/// The section a page's options are in.
pub(super) fn section(page: Page) -> &'static str {
    match page {
        Page::Picture => "picture",
        Page::Untested => "untested",
        Page::RayTracing => "ray_tracing",
        Page::Launcher => "launcher",
    }
}

impl File {
    pub(super) fn parse(text: &str) -> File {
        // A byte order mark (an editor's "UTF-8 with BOM") would otherwise
        // stay on the first line and hide its key, as `controls.ini` skips it.
        File {
            lines: text.trim_start_matches('\u{FEFF}').lines().map(str::to_owned).collect(),
        }
    }

    /// Lines that are not entries, comments, blank or a section header.
    pub(super) fn strays(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            let t = l.trim();
            let plain = t.is_empty()
                || t.starts_with([';', '#'])
                || (t.starts_with('[') && t.ends_with(']'));
            (!plain && entry(l).is_none()).then_some(i + 1)
        })
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            entry(l).map(|(key, value)| Entry {
                line: i + 1,
                key,
                value,
            })
        })
    }

    /// Rewrites the two comment lines above each option's line to this
    /// build's (its label and what it does, its values and when a change
    /// takes effect), so that a file an older build wrote lists the values
    /// this one takes (the launcher reads them there). Lines that are not
    /// such comments are left; true if any changed.
    pub(super) fn refresh_comments(&mut self) -> bool {
        let mut changed = false;
        for i in 2..self.lines.len() {
            let Some((key, _)) = entry(&self.lines[i]) else { continue };
            let Some(s) = SETTINGS.iter().find(|s| s.key == key && s.page != Page::Launcher) else { continue };
            if !(self.lines[i - 1].trim_start().starts_with("; Values:") && self.lines[i - 2].trim_start().starts_with(';')) {
                continue;
            }
            let fresh = block(s);
            for (at, line) in [(i - 2, &fresh[0]), (i - 1, &fresh[1])] {
                if self.lines[at] != *line {
                    self.lines[at] = line.clone();
                    changed = true;
                }
            }
        }
        changed
    }

    /// Moves each option whose line is in another section than its page's
    /// (one a later build regrouped, as the ray-tracing page) to its own:
    /// its line and the comment lines above it taken out, then put back by
    /// [`File::add_missing`] with its value; true if any moved.
    pub(super) fn regroup(&mut self) -> bool {
        let mut moved: Vec<(&'static Setting, String)> = Vec::new();
        let mut current = String::new();
        let mut i = 0;
        while i < self.lines.len() {
            let t = self.lines[i].trim().to_owned();
            if t.starts_with('[') && t.ends_with(']') {
                current = t[1..t.len() - 1].to_owned();
                i += 1;
                continue;
            }
            let found = entry(&self.lines[i]).and_then(|(key, value)| {
                SETTINGS.iter().find(|s| s.key == key && s.page != Page::Launcher).map(|s| (s, value.to_owned()))
            });
            match found {
                Some((s, value)) if section(s.page) != current => {
                    // The entry, its comment lines, and one blank line before them.
                    let mut first = i;
                    while first > 0 && self.lines[first - 1].trim_start().starts_with(';') && i - first < 2 {
                        first -= 1;
                    }
                    if first > 0 && self.lines[first - 1].trim().is_empty() {
                        first -= 1;
                    }
                    self.lines.drain(first..=i);
                    moved.push((s, value));
                    i = first;
                }
                _ => i += 1,
            }
        }
        if moved.is_empty() {
            return false;
        }
        self.add_missing();
        for (s, value) in moved {
            self.set(s.key, &value, s.page);
        }
        true
    }

    /// Adds each option of this build the file has no line for (one of
    /// the settings file's pages), at default with its two comment lines,
    /// at the end of its section (or of the file, under its header); true
    /// if any was added.
    pub(super) fn add_missing(&mut self) -> bool {
        let have: std::collections::HashSet<String> = self.entries().map(|e| e.key.to_owned()).collect();
        let mut added = false;
        for s in SETTINGS.iter().filter(|s| s.page != Page::Launcher && !have.contains(s.key)) {
            let block = block(s);
            let header = format!("[{}]", section(s.page));
            match self.lines.iter().position(|l| l.trim() == header) {
                Some(start) => {
                    let end = self.lines[start + 1..]
                        .iter()
                        .position(|l| l.trim().starts_with('['))
                        .map_or(self.lines.len(), |n| start + 1 + n);
                    let after = (start + 1..end).rev().find(|&i| entry(&self.lines[i]).is_some()).unwrap_or(start);
                    let mut at = after + 1;
                    for line in std::iter::once(String::new()).chain(block) {
                        self.lines.insert(at, line);
                        at += 1;
                    }
                }
                None => {
                    self.lines.push(String::new());
                    self.lines.push(header);
                    self.lines.push(String::new());
                    self.lines.extend(block);
                }
            }
            added = true;
        }
        added
    }

    /// `key = value` in place of the key's last line; a key the file does
    /// not have goes at the end of its section, a section it does not have
    /// at the end of the file.
    pub(super) fn set(&mut self, key: &str, value: &str, page: Page) {
        let line = format!("{key} = {value}");
        if let Some(i) = self
            .lines
            .iter()
            .rposition(|l| entry(l).is_some_and(|(k, _)| k == key))
        {
            self.lines[i] = line;
            return;
        }
        let header = format!("[{}]", section(page));
        match self.lines.iter().position(|l| l.trim() == header) {
            Some(start) => {
                // After the section's last entry, or its header.
                let end = self.lines[start + 1..]
                    .iter()
                    .position(|l| l.trim().starts_with('['))
                    .map_or(self.lines.len(), |n| start + 1 + n);
                let after = (start + 1..end)
                    .rev()
                    .find(|&i| entry(&self.lines[i]).is_some())
                    .unwrap_or(start);
                self.lines.insert(after + 1, line);
            }
            None => {
                self.lines.push(String::new());
                self.lines.push(header);
                self.lines.push(line);
            }
        }
    }

    pub(super) fn text(&self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

/// The values an option takes, for its comment and for a warning.
pub(super) fn values(setting: &Setting) -> String {
    let numbers: Vec<Option<i64>> = setting
        .choices
        .iter()
        .map(|c| c.text.parse::<i64>().ok().filter(|&n| n as f64 == c.value))
        .collect();
    let consecutive = numbers.len() > 4
        && numbers.iter().all(Option::is_some)
        && numbers
            .windows(2)
            .all(|w| w[1].unwrap() == w[0].unwrap() + 1);
    if consecutive {
        return format!(
            "default, {} to {}",
            setting.choices[0].text,
            setting.choices[setting.choices.len() - 1].text
        );
    }
    let mut out = String::from("default");
    for c in setting.choices {
        out.push_str(", ");
        out.push_str(c.text);
    }
    out
}

/// When a change takes effect, as the file's comments say it (always English).
pub(super) fn when(when: When) -> String {
    match when {
        When::Now => "Takes effect at once.".into(),
        When::Reset => "Takes effect at once: the title makes its renderer's resources again.".into(),
        When::Start(why) => format!("Takes effect at the next start ({why})."),
    }
}

/// Localised version of [`when`] for the F10 overlay menu.
pub(super) fn when_localized(when: When) -> String {
    match when {
        When::Now => larp_core::i18n::text("menu.effect.now").to_owned(),
        When::Reset => larp_core::i18n::text("menu.effect.reset").to_owned(),
        When::Start(why) => larp_core::i18n::format("menu.effect.start", &[&localize_start_reason(why)]),
    }
}

fn localize_start_reason(why: &str) -> &str {
    let key = match why {
        "the title makes its window and back buffers at this size once, at start" => "setting.start_reason.resolution",
        "no hook of the condition of the settings manager's update" => "setting.start_reason.no_update_hook",
        "neither DLSS nor FSR is there, or no hook of the title's frame reset" => "setting.start_reason.no_upscaler_or_reset",
        _ => return why,
    };
    larp_core::i18n::text(key)
}

/// An option's lines in the file: its label and what it does, its values
/// and when a change takes effect, and its line at default.
fn block(s: &Setting) -> Vec<String> {
    let mut tail = format!("Values: {}. {}", values(s), when(s.when));
    match s.env {
        Some(var) if s.key == "frame_rate" => tail.push_str(&format!(" {var} is used only while this is default.")),
        Some(var) => tail.push_str(&format!(" {var} wins over it.")),
        None => {}
    }
    vec![format!("; {}. {}", s.label, s.about), format!("; {tail}"), format!("{} = default", s.key)]
}

/// The file as it is written when there is none: every option at its
/// default, which leaves the title's own values.
pub(super) fn default_text() -> String {
    let mut out = String::from(
        "; The compatibility layer's settings for this title: the title's graphics settings, which the
; console build has no menu for, and the layer's own options.
;
; `default` leaves the title's own value (the layer's, for one of the layer's options): with every key at
; default this file changes nothing. The menu over the game (F10) shows the same options and writes
; each change here at once, keeping these comments. An environment variable that sets the same thing
; (each option's comment names it) wins over this file. Unknown keys and values not listed are
; reported in the log and ignored.
",
    );
    for page in [Page::Picture, Page::RayTracing, Page::Untested] {
        out.push('\n');
        match page {
            Page::Picture => out.push_str("; Settings whose effect was read in the title's code.\n"),
            Page::Untested => out.push_str(
                "; Untested: settings the title reads whose effect on this host is not known. Quality levels:\n\
                 ; low, medium, high, ultra.\n",
            ),
            Page::RayTracing => out.push_str(
                "; Ray tracing: the ray-traced effects and the shadows, reflections and lighting they may drive, together\n\
                 ; (untested like the section below). Quality levels: low, medium, high, ultra.\n",
            ),
            Page::Launcher => {}
        }
        out.push_str(&format!("[{}]\n", section(page)));
        for s in SETTINGS.iter().filter(|s| s.page == page) {
            out.push('\n');
            for line in block(s) {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_does_not_hide_the_first_line() {
        // Notepad's "UTF-8 with BOM" and PowerShell 5's `-Encoding UTF8`
        // start the file with U+FEFF.
        let file = File::parse("\u{FEFF}upscaler = fsr ; comment\n[picture]\nreflex = on\n");
        let entries: Vec<(&str, &str)> = file.entries().map(|e| (e.key, e.value)).collect();
        assert_eq!(entries, [("upscaler", "fsr"), ("reflex", "on")]);
        assert_eq!(file.strays().count(), 0);

        let commented = File::parse("\u{FEFF}; The settings\n[picture]\n");
        assert_eq!(commented.strays().count(), 0);
    }
}
