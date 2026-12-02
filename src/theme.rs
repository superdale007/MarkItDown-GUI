//! Colours and widget styling for the light and dark looks.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Theme,
    Visuals,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub code_bg: Color32,
}

pub const ACCENT: Color32 = Color32::from_rgb(99, 102, 241);

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(15, 17, 23),
            panel: Color32::from_rgb(22, 25, 33),
            card: Color32::from_rgb(30, 34, 45),
            card_hover: Color32::from_rgb(38, 43, 57),
            border: Color32::from_rgb(45, 50, 64),
            text: Color32::from_rgb(230, 232, 240),
            muted: Color32::from_rgb(140, 146, 165),
            accent: ACCENT,
            accent_soft: Color32::from_rgba_unmultiplied(99, 102, 241, 46),
            good: Color32::from_rgb(52, 211, 153),
            warn: Color32::from_rgb(251, 191, 36),
            bad: Color32::from_rgb(248, 113, 113),
            code_bg: Color32::from_rgb(18, 20, 27),
        }
    } else {
        Palette {
            bg: Color32::from_rgb(244, 245, 250),
            panel: Color32::from_rgb(255, 255, 255),
            card: Color32::from_rgb(247, 248, 252),
            card_hover: Color32::from_rgb(238, 240, 250),
            border: Color32::from_rgb(222, 225, 236),
            text: Color32::from_rgb(28, 31, 43),
            muted: Color32::from_rgb(106, 112, 132),
            accent: ACCENT,
            accent_soft: Color32::from_rgba_unmultiplied(99, 102, 241, 30),
            good: Color32::from_rgb(16, 163, 110),
            warn: Color32::from_rgb(202, 138, 4),
            bad: Color32::from_rgb(220, 38, 38),
            code_bg: Color32::from_rgb(250, 250, 253),
        }
    }
}

pub fn install(ctx: &egui::Context) {
    for (theme, dark) in [(Theme::Dark, true), (Theme::Light, false)] {
        ctx.style_mut_of(theme, |style| {
            let p = palette(dark);
            let mut v = if dark { Visuals::dark() } else { Visuals::light() };
            v.panel_fill = p.panel;
            v.window_fill = p.panel;
            v.extreme_bg_color = p.code_bg;
            v.text_edit_bg_color = Some(p.code_bg);
            v.faint_bg_color = p.card;
            v.window_stroke = Stroke::new(1.0, p.border);
            v.window_corner_radius = CornerRadius::same(14);
            v.menu_corner_radius = CornerRadius::same(10);
            v.window_shadow = Shadow {
                offset: [0, 8],
                blur: 28,
                spread: 0,
                color: Color32::from_black_alpha(if dark { 120 } else { 40 }),
            };
            v.popup_shadow = Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: Color32::from_black_alpha(if dark { 100 } else { 30 }),
            };
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = p.accent.gamma_multiply(0.45);
            v.selection.stroke = Stroke::new(1.0, p.accent);
            v.code.bg_color = p.card;
            let r = CornerRadius::same(8);
            let w = &mut v.widgets;
            w.noninteractive.bg_fill = p.panel;
            w.noninteractive.weak_bg_fill = p.panel;
            w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
            w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
            w.noninteractive.corner_radius = r;
            w.inactive.bg_fill = p.card;
            w.inactive.weak_bg_fill = p.card;
            w.inactive.bg_stroke = Stroke::new(1.0, p.border);
            w.inactive.fg_stroke = Stroke::new(1.0, p.text);
            w.inactive.corner_radius = r;
            w.hovered.bg_fill = p.card_hover;
            w.hovered.weak_bg_fill = p.card_hover;
            w.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.7));
            w.hovered.fg_stroke = Stroke::new(1.0, p.text);
            w.hovered.corner_radius = r;
            w.hovered.expansion = 0.0;
            w.active.bg_fill = p.accent_soft;
            w.active.weak_bg_fill = p.accent_soft;
            w.active.bg_stroke = Stroke::new(1.0, p.accent);
            w.active.fg_stroke = Stroke::new(1.0, p.text);
            w.active.corner_radius = r;
            w.active.expansion = 0.0;
            w.open = w.active;
            style.visuals = v;

            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.interact_size.y = 28.0;
            style.spacing.window_margin = Margin::same(16);
            style.spacing.menu_margin = Margin::same(8);
            style.text_styles = [
                (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
            ]
            .into();
        });
    }
}

pub fn ext_color(ext: &str) -> Color32 {
    match ext {
        "pdf" => Color32::from_rgb(239, 68, 68),
        "docx" | "doc" | "odt" | "rtf" => Color32::from_rgb(59, 130, 246),
        "pptx" | "ppt" => Color32::from_rgb(249, 115, 22),
        "xlsx" | "xls" | "csv" => Color32::from_rgb(34, 197, 94),
        "html" | "htm" | "xml" => Color32::from_rgb(168, 85, 247),
        "epub" => Color32::from_rgb(236, 72, 153),
        "json" | "ipynb" => Color32::from_rgb(234, 179, 8),
        _ => Color32::from_rgb(100, 116, 139),
    }
}
