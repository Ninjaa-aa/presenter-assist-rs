//! The command line.

use std::ffi::OsString;

use pa_platform::Command;

pub const USAGE: &str = "\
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
  explain   Ctrl+Alt+Enter     explain the screen
  ask       Ctrl+Alt+A         type a question about the screen
  ask-only  Ctrl+Alt+Shift+A   type a question without the screen
  capture   Ctrl+Alt+C         capture now, ask about it next
  extract   Ctrl+Alt+X         pull the text and data off the screen
  click     Ctrl+Alt+Space     let the card take clicks, or not
  card      Ctrl+Alt+H         hide or show the card
  quit      Ctrl+Alt+Q         quit
";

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
