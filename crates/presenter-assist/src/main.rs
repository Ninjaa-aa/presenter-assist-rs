//! Presenter Assist: a private overlay for your own presentations and work
//! walkthroughs. It explains the screen, answers typed questions and pulls
//! the text off the screen, and stays out of screen shares where the
//! platform allows.

// No console window on Windows: the overlay is its only window.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod card;
mod cli;
mod thumbnail;
mod worker;

use std::process::ExitCode;

use eframe::egui;
use pa_core::{Config, OverlayState, Platform};
use pa_platform::{Command, instance};
use pa_store::Store;

use crate::app::{Message, OverlayApp, Parts, Prompt};
use crate::cli::Invocation;
use crate::worker::Worker;

const APP_ID: &str = "presenter-assist";

fn main() -> ExitCode {
    let result = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Invocation::Run) => run(),
        Ok(Invocation::Send(command)) => forward(command),
        Ok(Invocation::SetupCapture) => setup_capture(),
        Ok(Invocation::CheckCapture) => check_capture(),
        Ok(Invocation::InstallShortcuts) => install_shortcuts(),
        Ok(Invocation::RemoveShortcuts) => remove_shortcuts(),
        Ok(Invocation::Help) => {
            say(cli::USAGE);
            Ok(())
        }
        Ok(Invocation::Version) => {
            say(&format!("presenter-assist {}", env!("CARGO_PKG_VERSION")));
            Ok(())
        }
        Err(e) => {
            eprintln!("presenter-assist: {e}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("presenter-assist: {e}");
            ExitCode::FAILURE
        }
    }
}

#[allow(clippy::print_stdout)] // The command line's own output.
fn say(text: &str) {
    println!("{}", text.trim_end());
}

type Result<T = ()> = std::result::Result<T, String>;

fn store() -> Result<Store> {
    Store::open().map_err(|e| e.to_string())
}

fn wayland() -> bool {
    cfg!(target_os = "linux") && std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland")
}

fn forward(command: Command) -> Result {
    let dir = instance::runtime_dir(store()?.dir());
    instance::send(&dir, command).map_err(|e| match e.kind() {
        std::io::ErrorKind::Unsupported => e.to_string(),
        _ => "Presenter Assist is not running.".to_owned(),
    })
}

#[cfg(target_os = "linux")]
fn setup_capture() -> Result {
    if !wayland() {
        say("This is not a Wayland session: captures need no setup.");
        return Ok(());
    }
    say("GNOME will ask which screen to share. Pick the screen you present, then click Share.");
    say(&pa_capture::portal::setup(&store()?).map_err(|e| e.to_string())?);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn setup_capture() -> Result {
    say("Captures need no setup on this system.");
    Ok(())
}

fn check_capture() -> Result {
    let started = std::time::Instant::now();
    let jpeg = pa_capture::for_session(store()?, wayland())
        .capture()
        .map_err(|e| e.to_string())?;
    say(&format!(
        "Capture works: {}x{} in {} ms, with no dialog.",
        jpeg.width,
        jpeg.height,
        started.elapsed().as_millis()
    ));
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_shortcuts() -> Result {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let clashes = pa_platform::gnome_shortcuts::install(&exe).map_err(|e| e.to_string())?;
    say("Shortcuts added (Settings > Keyboard > Custom Shortcuts):");
    for (command, binding) in Command::SHORTCUTS {
        say(&format!("  {binding:<26} {}", command.description()));
    }
    for binding in clashes {
        say(&format!(
            "Another custom shortcut also uses {binding}; change one of them in Settings."
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn install_shortcuts() -> Result {
    say("On this system the shortcuts work while Presenter Assist runs; nothing to install.");
    Ok(())
}

#[cfg(target_os = "linux")]
fn remove_shortcuts() -> Result {
    pa_platform::gnome_shortcuts::remove().map_err(|e| e.to_string())?;
    say("Shortcuts removed.");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn remove_shortcuts() -> Result {
    install_shortcuts()
}

/// What gnome-hide-from-capture does for this app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extension {
    /// Not running, or Mutter lacks the patch (then it isn't exported).
    Missing,
    /// Running, but presenter-assist isn't on its list of apps to hide.
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(dead_code, reason = "only GNOME has the extension")
    )]
    NotListed,
    Hiding,
}

/// What the platform offers, and a note when the overlay can't be hidden
/// although the config asks for it. `excluded`: Windows or macOS agreed to
/// leave the window out of captures.
fn platform(
    linux: bool,
    wants_hidden: bool,
    extension: Extension,
    excluded: bool,
) -> (Platform, Option<&'static str>) {
    let hidden = linux && wants_hidden && extension == Extension::Hiding;
    let note = match (linux && wants_hidden, extension) {
        (true, Extension::Missing) => Some(
            "Not hidden from screen shares: the GNOME extension gnome-hide-from-capture is not running.",
        ),
        (true, Extension::NotListed) => Some(
            "Not hidden from screen shares: add presenter-assist to gnome-hide-from-capture's apps to hide, then restart Presenter Assist.",
        ),
        _ => None,
    };
    let platform = Platform {
        protects_window: !linux && excluded,
        hidden_by_desktop: hidden,
        // The extension opens the prompt only for apps it hides.
        private_prompt: hidden,
    };
    (platform, note)
}

/// Finds the extension and, when it hides this app, its private prompt.
#[cfg(target_os = "linux")]
fn extension() -> (Extension, Option<Prompt>) {
    let Some(prompt) = pa_platform::prompt::PrivatePrompt::connect() else {
        return (Extension::Missing, None);
    };
    match prompt.hides(APP_ID) {
        Ok(true) => {}
        Ok(false) => return (Extension::NotListed, None),
        Err(e) => {
            eprintln!("presenter-assist: {e}");
            return (Extension::Missing, None);
        }
    }
    let ask: Prompt = std::sync::Arc::new(move || {
        prompt
            .ask(
                "Presenter Assist",
                "Type your question, Enter to send, Esc to cancel",
            )
            .map_err(|e| e.to_string())
    });
    (Extension::Hiding, Some(ask))
}

#[cfg(not(target_os = "linux"))]
fn extension() -> (Extension, Option<Prompt>) {
    (Extension::Missing, None)
}

/// Asks Windows or macOS to keep the window out of captures, when the
/// config wants it. A failure becomes a note on the card.
fn exclude_from_capture(
    window: Option<&pa_platform::OverlayWindow>,
    wants_hidden: bool,
    notes: &mut Vec<String>,
) -> bool {
    if cfg!(target_os = "linux") || !wants_hidden {
        return false;
    }
    match window.map(pa_platform::OverlayWindow::exclude_from_capture) {
        Some(Ok(())) => true,
        Some(Err(e)) => {
            notes.push(format!("Not hidden from screen shares: {e}"));
            false
        }
        None => {
            notes.push("Not hidden from screen shares: the window could not be prepared.".into());
            false
        }
    }
}

fn run() -> Result {
    let store = store()?;
    let dir = instance::runtime_dir(store.dir());
    let Some(claim) = instance::claim(&dir).map_err(|e| format!("could not start: {e}"))? else {
        // Already running: bring the card back instead.
        return instance::send_to_starting(&dir, Command::Show).map_err(|e| e.to_string());
    };
    if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
        return Err("Presenter Assist draws its window through X11 (XWayland on GNOME), and DISPLAY is not set.".into());
    }

    let loaded = store.load_config();
    let mut notes = loaded.notes;
    let (config, resolve_notes) = Config::resolve(loaded.raw, |name| std::env::var(name).ok());
    notes.extend(resolve_notes);
    let wants_hidden = config.hidden_from_capture;
    let (extension, prompt) = extension();
    let model = pa_providers::client_for(&config);
    if let Err(e) = &model {
        notes.push(e.to_string());
    }
    let config_path = loaded.path;
    let capture = pa_capture::for_session(store, wayland());

    let viewport = egui::ViewportBuilder::default()
        .with_title("Presenter Assist")
        .with_app_id(APP_ID)
        .with_inner_size([card::WIDTH, card::HEIGHT])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_active(false)
        .with_taskbar(false);
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Presenter Assist",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let window = match pa_platform::OverlayWindow::prepare(cc) {
                Ok(window) => Some(window),
                Err(e) => {
                    eprintln!("presenter-assist: {e}");
                    None
                }
            };
            let excluded = exclude_from_capture(window.as_ref(), wants_hidden, &mut notes);
            let linux = cfg!(target_os = "linux");
            let (platform, note) = platform(linux, wants_hidden, extension, excluded);
            notes.extend(note.map(str::to_owned));
            let (overlay, effects) = OverlayState::new(platform);
            let mut status = format!(
                "Ready. Ctrl+Alt+Enter explains the screen. Config: {}",
                config_path.display()
            );
            for note in notes {
                status.push_str("\n\n");
                status.push_str(&note);
            }
            let wake = ctx.clone();
            let (worker, events) = Worker::spawn(capture, model, move || wake.request_repaint())?;
            let (app, sender) = OverlayApp::new(
                &ctx,
                Parts {
                    overlay,
                    effects,
                    status,
                    worker,
                    events,
                    window,
                    prompt,
                },
            );
            listen(&claim, sender, &ctx)?;
            // The claim must live as long as the app.
            Ok(Box::new(Holder { app, _claim: claim }))
        }),
    )
    .map_err(|e| e.to_string())
}

/// Passes commands from shortcuts and other starts to the app.
fn listen(
    claim: &instance::Instance,
    sender: std::sync::mpsc::Sender<Message>,
    ctx: &egui::Context,
) -> std::io::Result<()> {
    let wake = ctx.clone();
    let forward = move |command| {
        let _ = sender.send(Message::Command(command));
        wake.request_repaint();
    };
    #[cfg(unix)]
    claim.listen(forward.clone())?;
    #[cfg(not(unix))]
    let _ = claim;
    #[cfg(any(windows, target_os = "macos"))]
    {
        let hotkeys =
            pa_platform::hotkeys::Hotkeys::register(forward).map_err(std::io::Error::other)?;
        // Registered for the life of the process.
        std::mem::forget(hotkeys);
    }
    Ok(())
}

/// Keeps the instance claim alive with the app.
struct Holder {
    app: OverlayApp,
    _claim: instance::Instance,
}

impl eframe::App for Holder {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        eframe::App::clear_color(&self.app, visuals)
    }
}

#[cfg(test)]
mod tests {
    use super::{Extension, platform};

    #[test]
    fn linux_counts_as_hidden_only_when_the_extension_lists_the_app() {
        let (p, note) = platform(true, true, Extension::Hiding, false);
        assert!(p.hidden_by_desktop && p.private_prompt && !p.protects_window);
        assert_eq!(note, None);

        let (p, note) = platform(true, true, Extension::NotListed, false);
        assert!(!p.hidden_by_desktop && !p.private_prompt);
        assert!(note.is_some_and(|n| n.contains("add presenter-assist")));

        let (p, note) = platform(true, true, Extension::Missing, false);
        assert!(!p.hidden_by_desktop && !p.private_prompt);
        assert!(note.is_some_and(|n| n.contains("not running")));
    }

    #[test]
    fn hiding_turned_off_needs_no_note() {
        let (p, note) = platform(true, false, Extension::Hiding, false);
        assert!(!p.hidden_by_desktop && !p.private_prompt);
        assert_eq!(note, None);
    }

    #[test]
    fn windows_and_macos_are_hidden_only_when_the_system_agreed() {
        let (p, note) = platform(false, true, Extension::Missing, true);
        assert!(p.protects_window && !p.hidden_by_desktop);
        assert_eq!(note, None);
        let (p, _) = platform(false, true, Extension::Missing, false);
        assert!(!p.protects_window);
    }
}
