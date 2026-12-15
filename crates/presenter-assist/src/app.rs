//! The overlay: applies the state machine's effects to the window, the
//! worker and the private prompt, and feeds their results back to it.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, ViewportCommand};
use pa_core::{Effect, Input, Jpeg, OverlayState, RequestKind};
use pa_platform::{Command, OverlayWindow, instance};

use crate::card::{self, TypingBox};
use crate::worker::{Event, Job, Worker};

/// How long the window stays hidden before a capture, so the compositor has
/// drawn the screen without it (only when it would show in the capture).
const STEP_ASIDE: Duration = Duration::from_millis(200);
/// How long the window stays unmapped to hand the keyboard back on X11.
const HAND_BACK: Duration = Duration::from_millis(100);
/// Margin from the screen's top-right corner.
const CORNER: f32 = 24.0;

/// A private prompt the app can use from another thread.
pub type Prompt = Arc<dyn Fn() -> Result<Option<String>, String> + Send + Sync>;

/// Commands from shortcuts, other starts and the private prompt.
pub enum Message {
    Command(Command),
    Input(Input),
    Status(String),
}

pub struct OverlayApp {
    overlay: OverlayState,
    status: String,
    typing: TypingBox,
    worker: Worker,
    events: Receiver<Event>,
    messages: Receiver<Message>,
    sender: Sender<Message>,
    window: Option<OverlayWindow>,
    prompt: Option<Prompt>,
    /// A job waiting for the window to step aside.
    pending: Option<(Instant, Job)>,
    stepped_aside: bool,
    /// When to show the window again after handing the keyboard back.
    reshow_at: Option<Instant>,
    placed: bool,
    pending_effects: Vec<Effect>,
    /// The held capture's thumbnail, with the capture it was made from.
    thumbnail: Option<(Jpeg, egui::TextureHandle)>,
    /// Keeps this the running instance for as long as the app lives.
    _claim: instance::Instance,
}

pub struct Parts {
    pub overlay: OverlayState,
    pub effects: Vec<Effect>,
    pub status: String,
    pub worker: Worker,
    pub events: Receiver<Event>,
    pub window: Option<OverlayWindow>,
    pub prompt: Option<Prompt>,
    /// The channel shortcuts and other starts reach the app through.
    pub messages: (Sender<Message>, Receiver<Message>),
    pub claim: instance::Instance,
}

impl OverlayApp {
    pub fn new(ctx: &egui::Context, parts: Parts) -> Self {
        card::style(ctx);
        let (sender, messages) = parts.messages;
        Self {
            overlay: parts.overlay,
            status: parts.status,
            typing: TypingBox::default(),
            worker: parts.worker,
            events: parts.events,
            messages,
            sender,
            window: parts.window,
            prompt: parts.prompt,
            pending: None,
            stepped_aside: false,
            reshow_at: None,
            placed: false,
            pending_effects: parts.effects,
            thumbnail: None,
            _claim: parts.claim,
        }
    }

    fn input(&mut self, ctx: &egui::Context, input: Input) {
        let effects = self.overlay.on(input);
        self.apply(ctx, effects);
    }

    fn command(&mut self, ctx: &egui::Context, command: Command) {
        if command == Command::Show && self.overlay.shown() {
            return;
        }
        self.input(ctx, input_for(command));
    }

    fn apply(&mut self, ctx: &egui::Context, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::SetClickThrough(through) => {
                    ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(through))
                }
                Effect::HideWindow => ctx.send_viewport_cmd(ViewportCommand::Visible(false)),
                Effect::ShowWindowInactive => self.show(ctx),
                Effect::Start {
                    kind,
                    image,
                    step_aside,
                } => self.run(ctx, Job::Answer { kind, image }, step_aside),
                Effect::Capture { step_aside } => self.run(ctx, Job::Capture, step_aside),
                Effect::PrivatePrompt => self.private_prompt(ctx),
                Effect::OpenTypingBox => {
                    self.typing = TypingBox {
                        text: String::new(),
                        focus: true,
                    };
                    self.focus(ctx, true);
                }
                Effect::CloseTypingBox => {
                    self.focus(ctx, false);
                    self.hand_back_keyboard(ctx);
                }
                Effect::Status(text) => {
                    // Errors also go to the terminal, for whoever started it.
                    if text.starts_with("Error") {
                        eprintln!("presenter-assist: {text}");
                    }
                    self.status = text;
                }
                Effect::Exit => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        ctx.request_repaint();
    }

    fn run(&mut self, ctx: &egui::Context, job: Job, step_aside: bool) {
        if step_aside {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            // The window comes back after the screen is read, not when a
            // keyboard hand-back ends.
            self.reshow_at = None;
            self.stepped_aside = true;
            self.pending = Some((Instant::now() + STEP_ASIDE, job));
            ctx.request_repaint_after(STEP_ASIDE);
        } else {
            self.worker.run(job);
        }
    }

    /// Shows the window again after a step aside or a keyboard hand-back,
    /// unless it was hidden on purpose meanwhile.
    fn reshow(&self, ctx: &egui::Context) {
        if self.overlay.shown() {
            self.show(ctx);
        }
    }

    /// Shows the window again, keeping it out of focus and the window lists.
    fn show(&self, ctx: &egui::Context) {
        if let Some(window) = &self.window
            && let Err(e) = window.before_show()
        {
            eprintln!("presenter-assist: {e}");
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    }

    fn focus(&self, ctx: &egui::Context, take: bool) {
        if let Some(window) = &self.window
            && let Err(e) = window.accept_focus(take)
        {
            eprintln!("presenter-assist: {e}");
        }
        if take {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
    }

    /// An X11 client can't focus another app's Wayland window, but GNOME
    /// focuses the previous window when the focused one unmaps: hide the
    /// window briefly, then show it again without focus.
    fn hand_back_keyboard(&mut self, ctx: &egui::Context) {
        if cfg!(target_os = "linux") {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.reshow_at = Some(Instant::now() + HAND_BACK);
            ctx.request_repaint_after(HAND_BACK);
        }
    }

    fn private_prompt(&self, ctx: &egui::Context) {
        let Some(prompt) = self.prompt.clone() else {
            return;
        };
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("prompt".into())
            .spawn(move || {
                let message = match prompt() {
                    Ok(Some(text)) => Message::Input(Input::Typed(text)),
                    Ok(None) => Message::Input(Input::CancelTyping),
                    Err(e) => {
                        let _ = sender.send(Message::Input(Input::CancelTyping));
                        Message::Status(format!("Error: the private prompt failed: {e}"))
                    }
                };
                let _ = sender.send(message);
                ctx.request_repaint();
            });
        if let Err(e) = spawned {
            self.sender.send(Message::Input(Input::CancelTyping)).ok();
            eprintln!("presenter-assist: {e}");
        }
    }

    fn drain(&mut self, ctx: &egui::Context) {
        let effects = std::mem::take(&mut self.pending_effects);
        if !effects.is_empty() {
            self.apply(ctx, effects);
        }
        if due(ctx, self.pending.as_ref().map(|(at, _)| *at))
            && let Some((_, job)) = self.pending.take()
        {
            self.worker.run(job);
        }
        if due(ctx, self.reshow_at) {
            self.reshow_at = None;
            self.reshow(ctx);
        }
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::ScreenRead => {
                    if std::mem::take(&mut self.stepped_aside) {
                        self.reshow(ctx);
                    }
                    if self.overlay.is_busy() {
                        self.status = "Thinking...".into();
                    }
                }
                Event::Done(input) => self.input(ctx, input),
            }
        }
        while let Ok(message) = self.messages.try_recv() {
            match message {
                Message::Command(command) => self.command(ctx, command),
                Message::Input(input) => self.input(ctx, input),
                Message::Status(text) => self.status = text,
            }
        }
    }

    /// Keeps the thumbnail in step with the held capture.
    fn sync_thumbnail(&mut self, ctx: &egui::Context) {
        let held = self.overlay.held();
        let current = self.thumbnail.as_ref().map(|(jpeg, _)| jpeg);
        match (held, current) {
            (None, Some(_)) => self.thumbnail = None,
            (Some(jpeg), current) if current.is_none_or(|c| !c.same_as(jpeg)) => {
                self.thumbnail = crate::thumbnail::thumbnail(jpeg).map(|image| {
                    let texture =
                        ctx.load_texture("held-capture", image, egui::TextureOptions::LINEAR);
                    (jpeg.clone(), texture)
                });
            }
            _ => {}
        }
    }

    /// Puts the window in the top-right corner of its screen once.
    fn place(&mut self, ctx: &egui::Context) {
        if self.placed {
            return;
        }
        if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
            let x = (screen.x - card::WIDTH - CORNER).max(0.0);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, CORNER * 2.0)));
            self.placed = true;
        }
    }
}

impl eframe::App for OverlayApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain(ctx);
        self.place(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_thumbnail(&ctx);
        let texture = self.thumbnail.as_ref().map(|(_, t)| t);
        let inputs = card::show(ui, &self.overlay, &self.status, &mut self.typing, texture);
        for input in inputs {
            self.input(&ctx, input);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// What a shortcut, a forwarded command or a card button asks the overlay.
pub fn input_for(command: Command) -> Input {
    match command {
        Command::Explain => Input::Request(RequestKind::Explain),
        Command::Extract => Input::Request(RequestKind::ExtractText),
        Command::Capture => Input::HoldCapture,
        Command::Ask => Input::OpenTyping { about_screen: true },
        Command::AskOnly => Input::OpenTyping {
            about_screen: false,
        },
        Command::ToggleClick => Input::ToggleClick,
        // A second start shows a hidden card.
        Command::ToggleCard | Command::Show => Input::ToggleCard,
        Command::Quit => Input::Quit,
    }
}

/// Whether a timer set for `at` has run out; if it hasn't, asks for a repaint
/// when it will.
fn due(ctx: &egui::Context, at: Option<Instant>) -> bool {
    let Some(at) = at else {
        return false;
    };
    let left = at.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return true;
    }
    ctx.request_repaint_after(left);
    false
}
