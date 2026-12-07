//! Shortcut check: do the workbench's own shortcuts get in each other's way,
//! and does the terminal host swallow any of them before they arrive?
//!
//! The second question is the practical one. A host such as Herdr binds keys of
//! its own (`F2` renames a tab); a key bound there never reaches the program in
//! the terminal, so the workbench shortcut on the same key silently does
//! nothing. Herdr keeps its bindings in a JSON file the user can edit, which
//! makes the overlap checkable from here.
//!
//! The check is read-only and never fails the caller: a missing or unreadable
//! keys file is a state of the report, not an error.
//!
//! [`WORKBENCH_KEYS`] is a hand-kept list — the key handlers are `match` arms
//! spread over `src/app/keyboard/`, there is no registry to derive it from.
//! **A new shortcut must be added here too**, or the check cannot see it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One workbench shortcut a host could intercept.
pub struct WorkbenchKey {
    /// Canonical notation, see [`canonical`]: `shift-f2`, `ctrl-p`.
    pub key: &'static str,
    pub action: &'static str,
}

const fn wk(key: &'static str, action: &'static str) -> WorkbenchKey {
    WorkbenchKey { key, action }
}

/// The shortcuts that belong to the workbench itself. Keys that only mean
/// something to the program inside a pane (typing, arrows, Ctrl+C) are not
/// listed: there the host and the inner program have to agree, not we.
pub const WORKBENCH_KEYS: &[WorkbenchKey] = &[
    wk("f1", "Toggle file browser"),
    wk("f2", "Toggle preview"),
    wk("f3", "Maximize/restore preview"),
    wk("f4", "Focus AI pane"),
    wk("f5", "Toggle LazyGit"),
    wk("f6", "Toggle terminal"),
    wk("f7", "Jump to ~/.claude"),
    wk("f8", "AI backend menu"),
    wk("f9", "File menu / copy output"),
    wk("f10", "About"),
    wk("f11", "Universal paste"),
    wk("f12", "Help"),
    wk("shift-f2", "Open in external editor"),
    wk("shift-f4", "Reader view"),
    wk("ctrl-f4", "Copy dialog"),
    wk("shift-f8", "Settings"),
    wk("shift-f9", "Copy last N lines"),
    wk("ctrl-f9", "Copy last N lines"),
    wk("ctrl-q", "Quit"),
    wk("ctrl-p", "Fuzzy finder"),
    wk("ctrl-o", "Open Markdown preview"),
    wk("ctrl-x", "Export Markdown / cut in editor"),
    wk("ctrl-s", "Selection mode / save in editor"),
    wk("ctrl-a", "Toggle autosave"),
    wk("ctrl-b", "Terminal pane prefix key"),
    wk("ctrl-z", "Undo in editor"),
    wk("ctrl-shift-z", "Redo in editor"),
    wk("ctrl-shift-w", "Setup wizard"),
    wk("alt-shift-left", "Resize pane"),
    wk("alt-shift-right", "Resize pane"),
    wk("alt-shift-up", "Resize pane"),
    wk("alt-shift-down", "Resize pane"),
    wk("shift-pageup", "Scroll back in pane"),
    wk("shift-pagedown", "Scroll forward in pane"),
];

/// Bring a key name into one comparable form: lower case, modifiers in a
/// fixed order, `-` as separator (`Shift+F2` and `shift-f2` become the same
/// string, as do `ctrl-shift-z` and `shift-ctrl-z`). Modifiers come first;
/// the key itself may be `-` or `+` (`cmd--`).
pub fn canonical(key: &str) -> String {
    const MODIFIERS: [&str; 5] = ["ctrl", "alt", "shift", "cmd", "fn"];
    let lower = key.trim().to_lowercase();
    let mut found = [false; MODIFIERS.len()];
    let mut rest = lower.as_str();
    loop {
        let split = rest
            .char_indices()
            .find(|&(i, c)| (c == '-' || c == '+') && i > 0)
            .map(|(i, _)| i);
        let Some(idx) = split else { break };
        let name = match &rest[..idx] {
            "control" => "ctrl",
            "option" | "opt" => "alt",
            "super" | "win" | "meta" | "command" => "cmd",
            other => other,
        };
        match MODIFIERS.iter().position(|m| *m == name) {
            // `idx + 1` is safe: the separator is ASCII.
            Some(pos) if rest.len() > idx + 1 => {
                found[pos] = true;
                rest = &rest[idx + 1..];
            }
            _ => break,
        }
    }
    let mut out = String::new();
    for (pos, name) in MODIFIERS.iter().enumerate() {
        if found[pos] {
            out.push_str(name);
            out.push('-');
        }
    }
    out.push_str(rest);
    out
}

/// `shift-f2` → `Shift+F2`, for people.
pub fn display(key: &str) -> String {
    canonical(key)
        .split_inclusive('-')
        .map(|part| {
            let (name, sep) = match part.strip_suffix('-') {
                Some(name) if !name.is_empty() => (name, "+"),
                _ => (part, ""),
            };
            let mut chars = name.chars();
            let shown = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            };
            shown + sep
        })
        .collect()
}

/// Keys the workbench lists more than once. Empty unless the table above was
/// edited carelessly; reported so the check also covers the workbench itself.
pub fn internal_duplicates() -> Vec<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for entry in WORKBENCH_KEYS {
        *seen.entry(canonical(entry.key)).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(key, _)| key)
        .collect()
}

fn workbench_action(key: &str) -> Option<&'static str> {
    let wanted = canonical(key);
    WORKBENCH_KEYS
        .iter()
        .find(|entry| canonical(entry.key) == wanted)
        .map(|entry| entry.action)
}

/// What the host does with a key the workbench also uses.
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    /// The host runs its own command; the workbench never sees the key.
    Intercepted {
        key: String,
        host_action: String,
        workbench_action: &'static str,
    },
    /// The host turns another key into this one (`Cmd+Left` → `Ctrl+A`), so
    /// pressing the host key triggers the workbench shortcut.
    Translated {
        host_key: String,
        sends: String,
        workbench_action: &'static str,
    },
}

/// Result of comparing one host keys file with the workbench.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HostCheck {
    pub findings: Vec<Finding>,
    /// Workbench keys the host explicitly hands to the terminal.
    pub passed_through: Vec<String>,
}

/// Compare a Herdr `keys.json` with the workbench shortcuts.
///
/// Herdr sections: `global` applies everywhere, `terminal` applies while a
/// terminal has the focus and wins over `global` there. An action is a command
/// name, `send:<text>` (types text into the terminal) or `terminal` (the
/// program gets the key). Other sections (`layout:…`, `mod:…`) do not apply
/// while a terminal is focused and are ignored.
pub fn check_herdr_keys(json: &str) -> Result<HostCheck, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let root = value
        .as_object()
        .ok_or("the keys file is not a JSON object")?;

    // Effective bindings in a terminal: global, overridden by terminal.
    let mut effective: BTreeMap<String, String> = BTreeMap::new();
    for section in ["global", "terminal"] {
        let keys = match root.get(section) {
            None => continue,
            Some(value) => value
                .as_object()
                .ok_or_else(|| format!("section \"{}\" is not a JSON object", section))?,
        };
        for (key, action) in keys {
            let action = match action {
                serde_json::Value::String(text) => text.clone(),
                // Object form: {"command": "...", "args": {...}}
                other => match other.get("command").and_then(|c| c.as_str()) {
                    Some(command) => command.to_string(),
                    // Not a binding we understand (null, a number): leave
                    // whatever the other section says about this key.
                    None => continue,
                },
            };
            effective.insert(canonical(key), action);
        }
    }

    let mut check = HostCheck::default();
    for (key, action) in &effective {
        if let Some(payload) = action.strip_prefix("send:") {
            // The key is replaced by text. Only a single control character can
            // be one of our shortcuts; escape sequences (function keys) are
            // not decoded.
            let mut chars = payload.chars();
            let sends = match (chars.next(), chars.next()) {
                (Some(c), None) if (1..=26).contains(&(c as u32)) => {
                    Some(format!("ctrl-{}", (b'a' + (c as u8) - 1) as char))
                }
                _ => None,
            };
            // `ctrl-a` → `send:\x01` types what the key types anyway.
            if sends.as_deref() == Some(key.as_str()) {
                continue;
            }
            if let Some(workbench_action) = sends.as_deref().and_then(workbench_action) {
                check.findings.push(Finding::Translated {
                    host_key: key.clone(),
                    sends: sends.unwrap_or_default(),
                    workbench_action,
                });
            }
            // A workbench key that types something else is gone for us too.
            if let Some(workbench_action) = workbench_action(key) {
                check.findings.push(Finding::Intercepted {
                    key: key.clone(),
                    host_action: "send text".to_string(),
                    workbench_action,
                });
            }
            continue;
        }
        let Some(workbench_action) = workbench_action(key) else {
            continue;
        };
        if action == "terminal" {
            check.passed_through.push(key.clone());
        } else {
            check.findings.push(Finding::Intercepted {
                key: key.clone(),
                host_action: action.clone(),
                workbench_action,
            });
        }
    }
    Ok(check)
}

/// Herdr's configuration directory, by the same rule Herdr uses.
pub fn herdr_config_dir() -> Option<PathBuf> {
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    env("HERDR_APP_HOME").or_else(|| {
        let config = env("XDG_CONFIG_HOME").or_else(|| dirs::home_dir().map(|h| h.join(".config")));
        config.map(|c| c.join("herdr-app"))
    })
}

/// Where Herdr is installed, if it is. Pure path lookups, no subprocess.
pub fn herdr_install_path() -> Option<PathBuf> {
    if let Some(path) = crate::clipboard::which("herdr-app") {
        return Some(path);
    }
    let home = dirs::home_dir();
    let mut candidates = vec![PathBuf::from("/Applications/Herdr.app")];
    if let Some(home) = &home {
        candidates.push(home.join("Applications/Herdr.app"));
        candidates.push(home.join(".local/bin/herdr-app"));
        candidates.push(home.join(".local/share/herdr-app"));
    }
    candidates.into_iter().find(|p| p.exists())
}

/// True when this process appears to run inside a Herdr terminal.
pub fn inside_herdr() -> bool {
    std::env::var("TERM_PROGRAM").is_ok_and(|v| v.eq_ignore_ascii_case("herdr"))
}

/// State of the host side of the check.
#[derive(Debug, Clone, PartialEq)]
pub enum HostState {
    /// No Herdr configuration found: nothing to compare with.
    NotFound,
    /// The keys file exists but could not be read or parsed.
    Unreadable {
        path: PathBuf,
        reason: String,
    },
    Checked {
        path: PathBuf,
        check: HostCheck,
    },
}

/// The whole check, ready to print.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub internal_duplicates: Vec<String>,
    pub host: HostState,
    pub inside_host: bool,
}

/// Run the check against the Herdr keys file on this machine.
pub fn run() -> Report {
    let host = match herdr_config_dir().map(|dir| dir.join("keys.json")) {
        Some(path) if path.is_file() => check_file(&path),
        _ => HostState::NotFound,
    };
    Report {
        internal_duplicates: internal_duplicates(),
        host,
        inside_host: inside_herdr(),
    }
}

fn check_file(path: &Path) -> HostState {
    let checked = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| check_herdr_keys(&text));
    match checked {
        Ok(check) => HostState::Checked {
            path: path.to_path_buf(),
            check,
        },
        Err(reason) => HostState::Unreadable {
            path: path.to_path_buf(),
            reason,
        },
    }
}

impl Report {
    /// Number of shortcuts that do not work: assigned twice, or taken by the
    /// host. A host key that merely types one of our shortcuts is a hint in
    /// the report, not a failure.
    pub fn problem_count(&self) -> usize {
        let host = match &self.host {
            HostState::Checked { check, .. } => check
                .findings
                .iter()
                .filter(|f| matches!(f, Finding::Intercepted { .. }))
                .count(),
            _ => 0,
        };
        host + self.internal_duplicates.len()
    }

    /// The report as plain lines, shared by `--shortcut-diag` and the help
    /// page.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.internal_duplicates.is_empty() {
            out.push(format!(
                "Workbench: {} shortcuts, none assigned twice",
                WORKBENCH_KEYS.len()
            ));
        } else {
            let keys: Vec<String> = self
                .internal_duplicates
                .iter()
                .map(|k| display(k))
                .collect();
            out.push(format!("Workbench: assigned twice: {}", keys.join(", ")));
        }

        match &self.host {
            HostState::NotFound => {
                out.push("Herdr: no keys file found, nothing to compare".to_string());
            }
            HostState::Unreadable { path, reason } => {
                out.push(format!("Herdr: cannot read {}: {}", path.display(), reason));
            }
            HostState::Checked { path, check } => {
                let running = if self.inside_host {
                    " (running inside Herdr)"
                } else {
                    ""
                };
                out.push(format!("Herdr: {}{}", path.display(), running));
                if check.findings.is_empty() {
                    out.push("  no collisions".to_string());
                }
                for finding in &check.findings {
                    out.push(match finding {
                        Finding::Intercepted {
                            key,
                            host_action,
                            workbench_action,
                        } => format!(
                            "  ✗ {}: Herdr runs \"{}\", the workbench never gets \"{}\"",
                            display(key),
                            host_action,
                            workbench_action
                        ),
                        Finding::Translated {
                            host_key,
                            sends,
                            workbench_action,
                        } => format!(
                            "  ! {}: Herdr sends {}, which the workbench reads as \"{}\"",
                            display(host_key),
                            display(sends),
                            workbench_action
                        ),
                    });
                }
                if !check.passed_through.is_empty() {
                    let keys: Vec<String> =
                        check.passed_through.iter().map(|k| display(k)).collect();
                    out.push(format!("  ✓ handed to the terminal: {}", keys.join(", ")));
                }
                if check
                    .findings
                    .iter()
                    .any(|f| matches!(f, Finding::Intercepted { .. }))
                {
                    out.push(
                        "  Fix: in the \"terminal\" section of that file set \"<key>\": \"terminal\""
                            .to_string(),
                    );
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_compare_regardless_of_spelling() {
        assert_eq!(canonical("Shift+F2"), "shift-f2");
        assert_eq!(canonical("shift-ctrl-z"), "ctrl-shift-z");
        assert_eq!(canonical("Option-Shift-Left"), "alt-shift-left");
        assert_eq!(canonical("cmd--"), "cmd--");
        assert_eq!(canonical("ctrl-+"), "ctrl-+");
        assert_eq!(canonical("f2"), "f2");
        assert_eq!(display("ctrl-shift-w"), "Ctrl+Shift+W");
        assert_eq!(display("f2"), "F2");
    }

    #[test]
    fn the_workbench_table_assigns_no_key_twice() {
        assert_eq!(internal_duplicates(), Vec::<String>::new());
    }

    #[test]
    fn herdr_defaults_collide_on_f2_and_shift_f2() {
        let check = check_herdr_keys(
            r#"{"global": {"f2": "tab.rename", "shift-f2": "space.rename", "cmd-t": "tab.new"},
                "terminal": {"cmd-c": "terminal.copy"}}"#,
        )
        .unwrap();
        assert_eq!(check.findings.len(), 2);
        assert!(check.findings.contains(&Finding::Intercepted {
            key: "f2".into(),
            host_action: "tab.rename".into(),
            workbench_action: "Toggle preview",
        }));
        assert!(check.passed_through.is_empty());
    }

    #[test]
    fn a_key_handed_to_the_terminal_is_no_collision() {
        let check =
            check_herdr_keys(r#"{"global": {"f2": "tab.rename"}, "terminal": {"f2": "terminal"}}"#)
                .unwrap();
        assert!(check.findings.is_empty());
        assert_eq!(check.passed_through, vec!["f2".to_string()]);
    }

    #[test]
    fn a_host_key_that_types_one_of_our_shortcuts_is_reported() {
        let check = check_herdr_keys(
            "{\"terminal\": {\"cmd-left\": \"send:\\u0001\", \"alt-left\": \"send:\\u001bb\", \
             \"ctrl-shift-w\": {\"command\": \"tab.close\"}}}",
        )
        .unwrap();
        assert!(check.findings.contains(&Finding::Translated {
            host_key: "cmd-left".into(),
            sends: "ctrl-a".into(),
            workbench_action: "Toggle autosave",
        }));
        assert!(check.findings.contains(&Finding::Intercepted {
            key: "ctrl-shift-w".into(),
            host_action: "tab.close".into(),
            workbench_action: "Setup wizard",
        }));
        assert_eq!(check.findings.len(), 2);
    }

    #[test]
    fn a_workbench_key_that_types_text_is_intercepted() {
        let check = check_herdr_keys(r#"{"terminal": {"f2": "send:hello"}}"#).unwrap();
        assert!(matches!(
            check.findings.as_slice(),
            [Finding::Intercepted { key, .. }] if key == "f2"
        ));
        // Typing its own control character is the key itself.
        let same = check_herdr_keys("{\"terminal\": {\"ctrl-a\": \"send:\\u0001\"}}").unwrap();
        assert!(same.findings.is_empty());
    }

    #[test]
    fn an_unreadable_binding_does_not_hide_the_global_one() {
        let check =
            check_herdr_keys(r#"{"global": {"f2": "tab.rename"}, "terminal": {"f2": null}}"#)
                .unwrap();
        assert!(matches!(
            check.findings.as_slice(),
            [Finding::Intercepted { host_action, .. }] if host_action == "tab.rename"
        ));
        assert!(check_herdr_keys(r#"{"global": ["f2"]}"#).is_err());
    }

    #[test]
    fn a_broken_keys_file_is_an_error_not_a_panic() {
        assert!(check_herdr_keys("not json").is_err());
        assert!(check_herdr_keys("[1, 2]").is_err());
        assert_eq!(check_herdr_keys("{}").unwrap(), HostCheck::default());
    }

    #[test]
    fn report_names_the_fix_only_when_a_key_is_intercepted() {
        let report = Report {
            internal_duplicates: Vec::new(),
            host: HostState::Checked {
                path: PathBuf::from("/x/keys.json"),
                check: check_herdr_keys(r#"{"global": {"f2": "tab.rename"}}"#).unwrap(),
            },
            inside_host: true,
        };
        let text = report.lines().join("\n");
        assert_eq!(report.problem_count(), 1);
        assert!(text.contains("✗ F2: Herdr runs \"tab.rename\""));
        assert!(text.contains("running inside Herdr"));
        assert!(text.contains("Fix:"));
    }
}
