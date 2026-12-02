//! Small custom-drawn widgets: logo, switches, chips, file cards and the
//! welcome screen.

use crate::app::{Doc, Status};
use crate::cleanup::Reason;
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, Sense,
    Stroke, StrokeKind, Vec2,
};

pub fn logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((size * 0.28) as u8), theme::ACCENT);
    let c = rect.center();
    let s = size / 30.0;
    let white = Stroke::new(2.4 * s, Color32::WHITE);
    let top = c.y - 6.0 * s;
    let bot = c.y + 6.0 * s;
    // "M"
    let x0 = c.x - 9.5 * s;
    let pts = [
        egui::pos2(x0, bot),
        egui::pos2(x0, top),
        egui::pos2(x0 + 4.0 * s, c.y + 1.0 * s),
        egui::pos2(x0 + 8.0 * s, top),
        egui::pos2(x0 + 8.0 * s, bot),
    ];
    for w in pts.windows(2) {
        painter.line_segment([w[0], w[1]], white);
    }
    // Down arrow
    let ax = c.x + 6.5 * s;
    painter.line_segment([egui::pos2(ax, top), egui::pos2(ax, bot)], white);
    painter.line_segment([egui::pos2(ax - 3.5 * s, bot - 3.5 * s), egui::pos2(ax, bot)], white);
    painter.line_segment([egui::pos2(ax + 3.5 * s, bot - 3.5 * s), egui::pos2(ax, bot)], white);
}

pub fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(icon).size(16.0)).min_size(Vec2::splat(32.0)).corner_radius(8))
        .on_hover_text(tip)
}

pub fn chip(ui: &mut egui::Ui, text: &str, dot: Color32, p: &Palette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.5), p.text);
    let size = Vec2::new(galley.size().x + 36.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() { p.card_hover } else { p.card };
    ui.painter().rect_filled(rect, 14, fill);
    ui.painter().rect_stroke(rect, 14, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ui.painter().circle_filled(egui::pos2(rect.left() + 14.0, rect.center().y), 4.0, dot);
    ui.painter().circle_filled(egui::pos2(rect.left() + 14.0, rect.center().y), 7.0, dot.gamma_multiply(0.25));
    ui.painter().galley(egui::pos2(rect.left() + 25.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    resp
}

pub fn section_title(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.label(RichText::new(text).size(15.0).strong().color(p.text));
}

pub fn group(ui: &mut egui::Ui, title: &str, p: &Palette, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(title).size(11.0).strong().color(p.muted));
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(12)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui);
        });
    ui.add_space(10.0);
}

/// An on/off switch.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = Vec2::new(36.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let dark = ui.visuals().dark_mode;
    let off_col = if dark { Color32::from_rgb(60, 66, 82) } else { Color32::from_rgb(203, 208, 222) };
    let mut fill = lerp_color(off_col, theme::ACCENT, t);
    if !ui.is_enabled() {
        fill = fill.gamma_multiply(0.45);
    }
    ui.painter().rect_filled(rect, 10, fill);
    let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 7.5, Color32::WHITE);
    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub fn option_row(ui: &mut egui::Ui, value: &mut bool, title: &str, hint: &str, p: &Palette) {
    ui.horizontal(|ui| {
        toggle(ui, value).on_hover_text(hint);
        ui.add_space(2.0);
        let r = ui.add(egui::Label::new(RichText::new(title).size(13.0).color(p.text)).sense(Sense::click()).selectable(false));
        if r.clicked() {
            *value = !*value;
        }
        r.on_hover_text(hint);
    });
}

pub fn stat_row(ui: &mut egui::Ui, label: &str, n: usize, color: Color32, p: &Palette) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.0, color);
        ui.label(RichText::new(label).size(12.5).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(n.to_string()).size(12.5).strong().color(p.text));
        });
    });
}

pub fn reason_color(r: Reason) -> Color32 {
    match r {
        Reason::HeaderFooter => Color32::from_rgb(129, 132, 255),
        Reason::PageNumber => Color32::from_rgb(14, 165, 233),
        Reason::Repeated => Color32::from_rgb(168, 85, 247),
        Reason::TocLeader => Color32::from_rgb(234, 179, 8),
        Reason::Image => Color32::from_rgb(236, 72, 153),
        Reason::Custom => Color32::from_rgb(249, 115, 22),
    }
}

pub fn reason_tag(ui: &mut egui::Ui, r: Reason) {
    let col = reason_color(r);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 6, col.gamma_multiply(0.16));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, r.label(), FontId::proportional(11.0), col);
}

pub fn ext_badge(ui: &mut egui::Ui, ext: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(size * 0.82, size), Sense::hover());
    let col = theme::ext_color(ext);
    let radius = CornerRadius::same((size * 0.2) as u8);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, col.gamma_multiply(0.18));
    painter.rect_stroke(rect, radius, Stroke::new(1.0, col.gamma_multiply(0.6)), StrokeKind::Inside);
    let label: String = if ext.is_empty() { "FILE".into() } else { ext.to_uppercase().chars().take(4).collect() };
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(size * 0.26), col);
}

pub enum CardAction {
    None,
    Select,
    Remove,
    Retry,
    Cancel,
}

pub fn file_card(ui: &mut egui::Ui, d: &Doc, selected: bool, p: &Palette) -> CardAction {
    let mut action = CardAction::None;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 58.0), Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    let fill = if selected { p.accent_soft } else if hovered { p.card_hover } else { p.card };
    ui.painter().rect_filled(rect, 10, fill);
    if selected {
        ui.painter().rect_stroke(rect, 10, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(10.0, 8.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    ext_badge(&mut child, &d.ext, 38.0);
    child.add_space(4.0);
    let text_w = (child.available_width() - 30.0).max(40.0);
    child.allocate_ui_with_layout(Vec2::new(text_w, 40.0), Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(1.0);
        ui.add(egui::Label::new(RichText::new(&d.name).size(13.0).strong().color(p.text)).truncate().selectable(false));
        let (txt, col) = match &d.status {
            Status::Queued => ("Waiting…".to_string(), p.muted),
            Status::Converting => {
                let l = d.live.lock().map(|l| l.clone()).unwrap_or_default();
                let mut t = match l.fraction {
                    Some(f) => format!("{:.0}%", f * 100.0),
                    None => "Converting…".to_string(),
                };
                if let Some(eta) = l.eta() {
                    t.push_str(&format!(" · {eta}"));
                } else if let (Some(pg), Some(n)) = (l.page, l.pages) {
                    t.push_str(&format!(" · page {pg}/{n}"));
                }
                (t, p.accent)
            }
            Status::Done => {
                let r = d.report.removed.len();
                let s = if d.saved_to.is_some() {
                    format!("✔ Saved · {} words", d.words_after)
                } else if r > 0 {
                    format!("✔ Ready · {r} noise lines removed")
                } else {
                    format!("✔ Ready · {} words", d.words_after)
                };
                (s, p.good)
            }
            Status::Failed(_) => ("⚠ Failed, click to see why".to_string(), p.bad),
        };
        ui.add(egui::Label::new(RichText::new(txt).size(11.5).color(col)).truncate().selectable(false));
    });
    child.with_layout(Layout::right_to_left(Align::Center), |ui| match &d.status {
        Status::Converting | Status::Queued => {
            if hovered || selected {
                if ui
                    .add(egui::Button::new(RichText::new("✖").size(11.0).color(p.muted)).small().frame(false))
                    .on_hover_text("Cancel this conversion")
                    .clicked()
                {
                    action = CardAction::Cancel;
                }
            } else {
                ui.add(egui::Spinner::new().size(16.0).color(p.accent));
            }
        }
        Status::Failed(_) => {
            if ui.add(egui::Button::new("⟳").small()).on_hover_text("Try again").clicked() {
                action = CardAction::Retry;
            }
        }
        Status::Done => {
            if (hovered || selected)
                && ui
                    .add(egui::Button::new(RichText::new("✖").size(11.0).color(p.muted)).small().frame(false))
                    .on_hover_text("Remove from list")
                    .clicked()
            {
                action = CardAction::Remove;
            }
        }
    });
    if d.status == Status::Converting {
        // Thin progress line along the bottom of the card.
        let f = d.live.lock().ok().and_then(|l| l.fraction);
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 5.0),
            egui::pos2(rect.right() - 10.0, rect.bottom() - 2.0),
        );
        paint_progress(ui, bar, f, p);
    }
    if matches!(action, CardAction::None) && resp.clicked() {
        action = CardAction::Select;
    }
    ui.add_space(2.0);
    action
}

/// A rounded progress bar; `None` shows a moving stripe (unknown length).
pub fn progress_bar(ui: &mut egui::Ui, fraction: Option<f32>, height: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    paint_progress(ui, rect, fraction, p);
}

pub fn paint_progress(ui: &egui::Ui, rect: egui::Rect, fraction: Option<f32>, p: &Palette) {
    let r = CornerRadius::same((rect.height() / 2.0).min(255.0) as u8);
    ui.painter().rect_filled(rect, r, p.border);
    match fraction {
        Some(f) => {
            let f = f.clamp(0.0, 1.0);
            if f > 0.0 {
                let mut fill = rect;
                fill.set_width((rect.width() * f).max(rect.height()));
                ui.painter().rect_filled(fill, r, p.accent);
            }
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let w = rect.width() * 0.3;
            let x = rect.left() - w + ((t * 0.7).fract()) * (rect.width() + w);
            let seg = egui::Rect::from_min_max(
                egui::pos2(x.max(rect.left()), rect.top()),
                egui::pos2((x + w).min(rect.right()), rect.bottom()),
            );
            if seg.width() > 0.0 {
                ui.painter().rect_filled(seg, r, p.accent);
            }
            ui.ctx().request_repaint();
        }
    }
}

pub fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let (dash, gap) = (6.0, 5.0);
    let r = rect.shrink(6.0);
    let seg = |a: egui::Pos2, b: egui::Pos2| {
        let len = a.distance(b);
        if len <= 0.0 {
            return;
        }
        let dir = (b - a) / len;
        let mut t = 0.0;
        while t < len {
            let e = (t + dash).min(len);
            painter.line_segment([a + dir * t, a + dir * e], stroke);
            t += dash + gap;
        }
    };
    seg(r.left_top(), r.right_top());
    seg(r.right_top(), r.right_bottom());
    seg(r.right_bottom(), r.left_bottom());
    seg(r.left_bottom(), r.left_top());
}

pub enum EmptyAction {
    Browse,
    Sample,
}

pub fn empty_state(ui: &mut egui::Ui, p: &Palette) -> Option<EmptyAction> {
    let mut action = None;
    let avail = ui.available_size();
    ui.add_space((avail.y * 0.5 - 200.0).max(10.0));
    ui.vertical_centered(|ui| {
        // Illustration: documents flowing into a Markdown page.
        let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 130.0), Sense::hover());
        let painter = ui.painter();
        let c = rect.center();
        let doc = |center: egui::Pos2, col: Color32, label: &str| {
            let r = egui::Rect::from_center_size(center, Vec2::new(56.0, 70.0));
            painter.rect_filled(r, 8, p.card);
            painter.rect_stroke(r, 8, Stroke::new(1.5, col), StrokeKind::Inside);
            for k in 0..3 {
                let y = r.top() + 14.0 + k as f32 * 9.0;
                painter.line_segment(
                    [egui::pos2(r.left() + 10.0, y), egui::pos2(r.right() - 10.0 - (k as f32) * 6.0, y)],
                    Stroke::new(2.0, p.border),
                );
            }
            let tag = egui::Rect::from_min_size(egui::pos2(r.left() + 8.0, r.bottom() - 22.0), Vec2::new(40.0, 15.0));
            painter.rect_filled(tag, 4, col);
            painter.text(tag.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.5), Color32::WHITE);
        };
        doc(c + Vec2::new(-122.0, -16.0), theme::ext_color("pdf"), "PDF");
        doc(c + Vec2::new(-62.0, 16.0), theme::ext_color("docx"), "DOCX");
        let a0 = c + Vec2::new(-18.0, 0.0);
        let a1 = c + Vec2::new(34.0, 0.0);
        let st = Stroke::new(3.0, p.accent);
        painter.line_segment([a0, a1], st);
        painter.line_segment([a1, a1 + Vec2::new(-9.0, -8.0)], st);
        painter.line_segment([a1, a1 + Vec2::new(-9.0, 8.0)], st);
        let r = egui::Rect::from_center_size(c + Vec2::new(102.0, 0.0), Vec2::new(80.0, 104.0));
        painter.rect_filled(r, 10, p.accent_soft);
        painter.rect_stroke(r, 10, Stroke::new(2.0, p.accent), StrokeKind::Inside);
        painter.text(egui::pos2(r.center().x, r.top() + 30.0), Align2::CENTER_CENTER, "M↓", FontId::proportional(26.0), p.accent);
        for k in 0..3 {
            let y = r.top() + 60.0 + k as f32 * 10.0;
            painter.line_segment(
                [egui::pos2(r.left() + 14.0, y), egui::pos2(r.right() - 14.0 - k as f32 * 8.0, y)],
                Stroke::new(2.0, p.accent.gamma_multiply(0.6)),
            );
        }

        ui.add_space(18.0);
        ui.label(RichText::new("Turn documents into clean Markdown").size(24.0).strong().color(p.text));
        ui.add_space(2.0);
        ui.label(
            RichText::new(
                "Drop Word, PDF, PowerPoint, Excel, HTML or text files. MarkItDown converts them,\n\
                 then the cleanup tool strips headers, footers and page numbers.",
            )
            .size(14.0)
            .color(p.muted),
        );
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let total = 176.0 + 156.0 + ui.spacing().item_spacing.x;
            ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
            let b = egui::Button::new(RichText::new("📄  Choose files…").strong().color(Color32::WHITE))
                .fill(p.accent)
                .corner_radius(10)
                .min_size(Vec2::new(176.0, 40.0));
            if ui.add(b).clicked() {
                action = Some(EmptyAction::Browse);
            }
            let b = egui::Button::new(RichText::new("✨  Try a sample").color(p.text))
                .corner_radius(10)
                .min_size(Vec2::new(156.0, 40.0));
            if ui.add(b).clicked() {
                action = Some(EmptyAction::Sample);
            }
        });
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            let formats = ["PDF", "DOCX", "PPTX", "XLSX", "HTML", "CSV", "EPUB", "TXT"];
            ui.spacing_mut().item_spacing.x = 6.0;
            let total = formats.len() as f32 * 52.0 - 6.0;
            ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
            for f in formats {
                let col = theme::ext_color(&f.to_lowercase());
                let (r, _) = ui.allocate_exact_size(Vec2::new(46.0, 22.0), Sense::hover());
                ui.painter().rect_filled(r, 6, col.gamma_multiply(0.16));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, f, FontId::proportional(11.0), col);
            }
        });
    });
    action
}
