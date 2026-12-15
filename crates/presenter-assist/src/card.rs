//! Draws the card: status or answer, the held capture, the typing box and,
//! when the card takes clicks, its buttons. Returns what the presenter did.

use eframe::egui::{self, Color32, CornerRadius, Key, Margin, RichText, ScrollArea, TextEdit};
use pa_core::{Input, OverlayState, RequestKind};

/// Card width in logical pixels; the window is this plus its margin.
pub const WIDTH: f32 = 420.0;
pub const HEIGHT: f32 = 320.0;
const MARGIN: f32 = 8.0;

const BACKGROUND: Color32 = Color32::from_rgba_premultiplied(20, 22, 28, 238);
const TEXT: Color32 = Color32::from_rgb(232, 234, 240);
const MUTED: Color32 = Color32::from_rgb(150, 156, 170);
const HELD: Color32 = Color32::from_rgb(120, 200, 160);

/// The typing box's text and whether it should take the keyboard.
#[derive(Debug, Default)]
pub struct TypingBox {
    pub text: String,
    pub focus: bool,
}

pub fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.visuals.window_fill = BACKGROUND;
        s.visuals.panel_fill = Color32::TRANSPARENT;
        s.visuals.override_text_color = Some(TEXT);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    });
}

/// Draws the card and returns the inputs it produced.
pub fn show(
    ui: &mut egui::Ui,
    overlay: &OverlayState,
    status: &str,
    typing: &mut TypingBox,
    thumbnail: Option<&egui::TextureHandle>,
) -> Vec<Input> {
    let mut inputs = Vec::new();
    if !overlay.card_visible() {
        return inputs;
    }
    egui::Frame::new()
        .fill(BACKGROUND)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .outer_margin(Margin::same(MARGIN as i8))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 2.0 * MARGIN - 28.0);
            ui.label(RichText::new(overlay.mode_text()).small().color(MUTED));
            if overlay.held().is_some() {
                ui.horizontal(|ui| {
                    if let Some(texture) = thumbnail {
                        ui.add(egui::Image::new(texture).max_width(96.0).corner_radius(4));
                    }
                    ui.label(
                        RichText::new("Capture held. Ctrl+Alt+A asks about it; Esc drops it.")
                            .small()
                            .color(HELD),
                    );
                });
            }
            if overlay.is_typing() && !overlay.is_locked() {
                typing_box(ui, typing, &mut inputs);
            }
            let reserve = if overlay.is_interactive() && !overlay.is_typing() {
                40.0
            } else {
                0.0
            };
            ScrollArea::vertical()
                .max_height((ui.available_height() - reserve).max(60.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(status).size(15.0))
                            .selectable(overlay.is_interactive()),
                    )
                });
            if overlay.is_interactive() && !overlay.is_typing() {
                buttons(ui, overlay, &mut inputs);
            }
        });
    inputs
}

fn typing_box(ui: &mut egui::Ui, typing: &mut TypingBox, inputs: &mut Vec<Input>) {
    let response = ui.add(
        TextEdit::singleline(&mut typing.text)
            .hint_text("Type your question, Enter to send")
            .desired_width(f32::INFINITY),
    );
    if std::mem::take(&mut typing.focus) {
        response.request_focus();
    }
    let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
    if escape {
        typing.text.clear();
        inputs.push(Input::CancelTyping);
    } else if enter && (response.lost_focus() || response.has_focus()) {
        inputs.push(Input::Typed(std::mem::take(&mut typing.text)));
    }
}

fn buttons(ui: &mut egui::Ui, overlay: &OverlayState, inputs: &mut Vec<Input>) {
    ui.add_enabled_ui(!overlay.is_busy(), |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Explain").clicked() {
                inputs.push(Input::Request(RequestKind::Explain));
            }
            if ui.button("Ask").clicked() {
                inputs.push(Input::OpenTyping { about_screen: true });
            }
            if ui.button("Capture").clicked() {
                inputs.push(Input::HoldCapture);
            }
            if ui.button("Extract text").clicked() {
                inputs.push(Input::Request(RequestKind::ExtractText));
            }
            if ui.button("Ask without screen").clicked() {
                inputs.push(Input::OpenTyping {
                    about_screen: false,
                });
            }
        });
    });
}
