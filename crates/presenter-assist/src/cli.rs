//! The command line.

use std::ffi::OsString;
use std::fmt::Write;

use pa_platform::Command;

const USAGE: &str = "\
Presenter Assist: a private overlay for your own presentations and walkthroughs.

Usage:
  presenter-assist                    start the overlay
  presenter-assist <command>          send a command to the running overlay
  presenter-assist --setup-capture    pick the screen once (Wayland), before you share
  presenter-assist --check-capture    take one capture with the saved choice
  presenter-assist shortcuts install  add the GNOME keyboard shortcuts
  presenter-assist shortcuts remove   remove them
  presenter-assist --help | --version

Commands and their shortcuts:
";

/// The help text, with the shortcut table built from [`Command::SHORTCUTS`].
pub fn usage() -> String {
    let mut text = USAGE.to_owned();
    for (command, _) in Command::SHORTCUTS {
        let key = command.key().unwrap_or_default();
        let _ = writeln!(
            text,
            "  {:<8}  {key:<16}  {}",
            command.name(),
            command.description()
        );
    }
    text
}

/// What this start of the program should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invocation {
    Run,
    Send(Command),
    SetupCapture,
    CheckCapture,
    InstallShortcuts,
    RemoveShortcuts,
    Help,
    Version,
}

/// Reads the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Invocation, String> {
    let args: Vec<String> = args
        .into_iter()
        .map(|a| {
            a.into_string()
                .map_err(|a| format!("not valid text: {a:?}"))
        })
        .collect::<Result<_, _>>()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(match args.as_slice() {
        [] => Invocation::Run,
        ["--help" | "-h" | "help"] => Invocation::Help,
        ["--version" | "-V"] => Invocation::Version,
        ["--setup-capture"] => Invocation::SetupCapture,
        ["--check-capture"] => Invocation::CheckCapture,
        ["shortcuts", "install"] => Invocation::InstallShortcuts,
        ["shortcuts", "remove"] => Invocation::RemoveShortcuts,
        [name] => Invocation::Send(
            Command::parse(name).ok_or_else(|| format!("unknown command: {name}"))?,
        ),
        _ => return Err(format!("unexpected arguments: {}", args.join(" "))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_lists_every_shortcut() {
        let help = usage();
        for (command, _) in Command::SHORTCUTS {
            let line = help
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("{} ", command.name())))
                .unwrap_or_else(|| panic!("no line for {}", command.name()));
            assert!(line.contains(&command.key().unwrap()), "{line}");
            assert!(line.ends_with(command.description()), "{line}");
        }
    }
}
