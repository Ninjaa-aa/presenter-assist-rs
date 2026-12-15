//! Presenter Assist: a private overlay for your own presentations and work
//! walkthroughs. It explains the screen, answers typed questions and pulls
//! the text off the screen, and stays out of screen shares where the
//! platform allows.

mod app;
mod card;
mod cli;
mod thumbnail;
mod worker;

use std::process::ExitCode;
use std::sync::Arc;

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
    instance::send(&dir, command).map_err(|_| "Presenter Assist is not running.".to_owned())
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

/// What the platform offers, and a note when the overlay can't be hidden
/// although the config asks for it.
fn platform(config: &Config, prompt: bool) -> (Platform, Option<&'static str>) {
    let protects = cfg!(any(windows, target_os = "macos")) && config.hidden_from_capture;
    let linux = cfg!(target_os = "linux");
    let hidden = linux && config.hidden_from_capture && prompt;
    let note = (linux && config.hidden_from_capture && !prompt).then_some(
        "Not hidden from screen shares: the GNOME extension gnome-hide-from-capture is not running.",
    );
    let platform = Platform {
        can_hover: false,
        protects_window: protects,
        hidden_by_desktop: hidden,
        private_prompt: prompt,
    };
    (platform, note)
}

#[cfg(target_os = "linux")]
fn private_prompt() -> Option<Prompt> {
    let prompt = pa_platform::prompt::PrivatePrompt::connect()?;
    Some(Arc::new(move || {
        prompt
            .ask(
                "Presenter Assist",
                "Type your question, Enter to send, Esc to cancel",
            )
            .map_err(|e| e.to_string())
    }))
}

#[cfg(not(target_os = "linux"))]
fn private_prompt() -> Option<Prompt> {
    None
}

fn run() -> Result {
    let store = store()?;
    let dir = instance::runtime_dir(store.dir());
    let Some(claim) = instance::claim(&dir).map_err(|e| format!("could not start: {e}"))? else {
        // Already running: bring the card back instead.
        return instance::send(&dir, Command::Show).map_err(|e| e.to_string());
    };
    if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
        return Err("Presenter Assist draws its window through X11 (XWayland on GNOME), and DISPLAY is not set.".into());
    }

    let loaded = store.load_config();
    let (config, mut notes) = Config::resolve(loaded.raw, |name| std::env::var(name).ok());
    let prompt = private_prompt();
    let (platform, note) = platform(&config, prompt.is_some());
    notes.extend(note.map(str::to_owned));
    let model = pa_providers::client_for(&config);
    if let Err(e) = &model {
        notes.push(e.to_string());
    }
    let (overlay, effects) = OverlayState::new(platform);
    let mut status = format!(
        "Ready. Ctrl+Alt+Enter explains the screen. Config: {}",
        loaded.path.display()
    );
    for note in notes {
        status.push_str("\n\n");
        status.push_str(&note);
    }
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
