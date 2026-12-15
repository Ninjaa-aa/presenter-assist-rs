//! GNOME keyboard shortcuts that run `presenter-assist <command>`, which
//! passes the command to the running overlay. GNOME runs them with no
//! window or notification, and they work while the overlay never has
//! keyboard focus.

use std::path::Path;
use std::process::Command as Process;

use crate::{Command, PlatformError};

const SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const BASE: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";
const PREFIX: &str = "presenter-assist-";

fn path(command: Command) -> String {
    format!("{BASE}{PREFIX}{}/", command.name())
}

/// Whether a custom-shortcut path is one [`install`] writes. Only exact
/// paths count: other apps' entries may start with the same name. A command
/// that is ever retired must stay matched here, so that installing or
/// removing still cleans up its old shortcut.
pub fn is_ours(path: &str) -> bool {
    Command::SHORTCUTS
        .iter()
        .any(|(command, _)| self::path(*command) == path)
}

/// Adds or updates the shortcuts in [`Command::SHORTCUTS`], all running
/// `exe`. Returns the bindings that another custom shortcut already uses;
/// GNOME then runs only one of them.
pub fn install(exe: &Path) -> Result<Vec<String>, PlatformError> {
    let current = read_list()?;
    let taken = taken_bindings(&current)?;
    let exe = exe
        .to_str()
        .ok_or_else(|| PlatformError::new("shortcut", "the program's path is not valid UTF-8"))?;
    let mut list: Vec<String> = current.into_iter().filter(|p| !is_ours(p)).collect();
    let mut clashes = Vec::new();
    for (command, binding) in Command::SHORTCUTS {
        let at = path(command);
        set_key(
            &at,
            "name",
            &quote(&format!("Presenter Assist: {}", command.description())),
        )?;
        set_key(
            &at,
            "command",
            &quote(&format!("{} {}", shell_quote(exe), command.name())),
        )?;
        set_key(&at, "binding", &quote(binding))?;
        if taken.iter().any(|t| t.eq_ignore_ascii_case(binding)) {
            clashes.push(binding.to_owned());
        }
        list.push(at);
    }
    gsettings(&["set", SCHEMA, "custom-keybindings", &format_strv(&list)])?;
    Ok(clashes)
}

/// Removes every shortcut [`install`] added.
pub fn remove() -> Result<(), PlatformError> {
    let current = read_list()?;
    let kept: Vec<String> = current.iter().filter(|p| !is_ours(p)).cloned().collect();
    if kept.len() != current.len() {
        gsettings(&["set", SCHEMA, "custom-keybindings", &format_strv(&kept)])?;
    }
    for path in current.iter().filter(|p| is_ours(p)) {
        let schema = format!("{SCHEMA}.custom-keybinding:{path}");
        for key in ["name", "command", "binding"] {
            gsettings(&["reset", &schema, key])?;
        }
    }
    Ok(())
}

fn read_list() -> Result<Vec<String>, PlatformError> {
    parse_strv(&gsettings(&["get", SCHEMA, "custom-keybindings"])?)
        .ok_or_else(|| PlatformError::new("shortcut", "could not read GNOME's custom shortcuts"))
}

/// Bindings used by custom shortcuts that are not ours.
fn taken_bindings(list: &[String]) -> Result<Vec<String>, PlatformError> {
    let mut taken = Vec::new();
    for path in list.iter().filter(|p| !is_ours(p)) {
        let schema = format!("{SCHEMA}.custom-keybinding:{path}");
        if let Some([binding]) = parse_strv(&format!(
            "[{}]",
            gsettings(&["get", &schema, "binding"])?.trim()
        ))
        .as_deref()
        {
            taken.push(binding.clone());
        }
    }
    Ok(taken)
}

fn set_key(path: &str, key: &str, value: &str) -> Result<(), PlatformError> {
    gsettings(&[
        "set",
        &format!("{SCHEMA}.custom-keybinding:{path}"),
        key,
        value,
    ])
    .map(drop)
}

fn gsettings(args: &[&str]) -> Result<String, PlatformError> {
    let out = Process::new("gsettings")
        .args(args)
        .output()
        .map_err(|e| PlatformError::new("gsettings", e))?;
    if !out.status.success() {
        return Err(PlatformError::new(
            "gsettings",
            String::from_utf8_lossy(&out.stderr).trim(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Reads a GVariant string array as gsettings prints it: `['a', 'b']`,
/// `@as []` or `[]`.
pub fn parse_strv(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let text = text.strip_prefix("@as").map_or(text, str::trim_start);
    let inner = text.strip_prefix('[')?.strip_suffix(']')?;
    let mut items = Vec::new();
    let mut chars = inner.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
        let Some(open) = chars.next() else {
            return Some(items);
        };
        if open != '\'' && open != '"' {
            return None;
        }
        let mut item = String::new();
        loop {
            match chars.next()? {
                '\\' => item.push(chars.next()?),
                c if c == open => break,
                c => item.push(c),
            }
        }
        items.push(item);
    }
}

/// Writes a GVariant string array.
pub fn format_strv(items: &[String]) -> String {
    if items.is_empty() {
        return "@as []".into();
    }
    format!(
        "[{}]",
        items
            .iter()
            .map(|i| quote(i))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// A GVariant string literal.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// A path as one word for GNOME's command line (GLib shell parsing).
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}
