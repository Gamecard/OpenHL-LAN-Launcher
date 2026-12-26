use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle, Visuals};

pub const BG_DARK: Color32 = Color32::from_rgb(15, 19, 30);
pub const BG_PANEL: Color32 = Color32::from_rgb(21, 27, 42);
pub const BG_CARD: Color32 = Color32::from_rgb(28, 36, 56);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(48, 60, 90);
pub const GOLD: Color32 = Color32::from_rgb(218, 173, 74);
pub const GOLD_HOVER: Color32 = Color32::from_rgb(236, 194, 98);
pub const GOLD_TEXT: Color32 = Color32::from_rgb(245, 214, 134);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(235, 239, 248);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(152, 165, 194);
pub const GREEN: Color32 = Color32::from_rgb(68, 206, 128);
pub const AMBER: Color32 = Color32::from_rgb(236, 176, 66);
pub const RED: Color32 = Color32::from_rgb(228, 92, 92);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_DARK;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(10, 13, 22);
    visuals.faint_bg_color = BG_CARD;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(35, 45, 70);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(35, 45, 70);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(47, 60, 92);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(47, 60, 92);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(56, 72, 110);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(56, 72, 110);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, GOLD_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgb(76, 62, 30);
    visuals.selection.stroke = Stroke::new(1.0_f32, GOLD);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(22.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
}

pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .color(Color32::from_rgb(20, 16, 8))
            .strong()
            .size(16.0),
    )
    .fill(GOLD)
    .stroke(Stroke::new(1.0_f32, GOLD_HOVER))
    .corner_radius(CornerRadius::same(8))
}

pub fn danger_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .color(Color32::WHITE)
            .strong()
            .size(15.0),
    )
    .fill(Color32::from_rgb(168, 48, 48))
    .stroke(Stroke::new(1.0_f32, RED))
    .corner_radius(CornerRadius::same(8))
}
