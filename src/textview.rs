//! A fast read-only text view for big documents.
//!
//! The text is laid out once (in chunks of lines) and kept until the text, the
//! width or the colours change. Each frame only the chunks inside the visible
//! part of the scroll area are drawn, so scrolling stays smooth however long the
//! document is. Text can still be selected and copied.

use eframe::egui::{self, Color32, FontId, Galley, ScrollArea, text::LayoutJob};
use std::sync::Arc;

const LINES_PER_CHUNK: usize = 40;

#[derive(PartialEq, Clone, Copy)]
struct Key {
    doc: u64,
    version: u64,
    original: bool,
    wrap: bool,
    width: i32,
    color: Color32,
}

pub struct TextCache {
    key: Key,
    chunks: Vec<Arc<Galley>>,
    tops: Vec<f32>,
    height: f32,
    width: f32,
}

/// Show `text` (a document's Markdown, or its text before cleanup when
/// `original` is set). `version` must change whenever the text changes.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    cache: &mut Option<TextCache>,
    doc: u64,
    version: u64,
    original: bool,
    text: &str,
    wrap: bool,
    color: Color32,
) {
    // Round the width so a small resize doesn't redo the whole layout.
    let avail = (ui.available_width() - 14.0).max(100.0);
    let width = if wrap { ((avail / 16.0).floor() * 16.0) as i32 } else { -1 };
    let key = Key { doc, version, original, wrap, width, color };
    if cache.as_ref().is_none_or(|c| c.key != key) {
        *cache = Some(build(ui, key, text));
    }
    let c = cache.as_ref().expect("text cache");

    let area = if wrap { ScrollArea::vertical() } else { ScrollArea::both() };
    area.id_salt(("text", doc, original)).auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
        let origin = ui.min_rect().min;
        ui.set_height(c.height);
        if !wrap {
            ui.set_width(c.width);
        }
        let first = c.tops.partition_point(|t| *t <= viewport.min.y).saturating_sub(1);
        for i in first..c.chunks.len() {
            let top = c.tops[i];
            if top > viewport.max.y {
                break;
            }
            let g = c.chunks[i].clone();
            let rect = egui::Rect::from_min_size(origin + egui::vec2(0.0, top), g.size());
            ui.put(rect, egui::Label::new(g).selectable(true));
        }
    });
}

fn build(ui: &egui::Ui, key: Key, text: &str) -> TextCache {
    let owned;
    let text = if key.original && text.contains('\u{c}') {
        owned = text.replace('\u{c}', "\n⏎ ─── page break ───\n");
        owned.as_str()
    } else {
        text
    };
    let font = FontId::monospace(13.0);
    let max_width = if key.wrap { key.width as f32 } else { f32::INFINITY };
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let painter = ui.painter();
    let mut chunks = Vec::with_capacity(lines.len() / LINES_PER_CHUNK + 1);
    let mut tops = Vec::with_capacity(chunks.capacity());
    let mut y = 0.0;
    let mut width: f32 = 0.0;
    for chunk in lines.chunks(LINES_PER_CHUNK) {
        let mut job = LayoutJob::simple(chunk.join("\n"), font.clone(), key.color, max_width);
        job.wrap.max_width = max_width;
        let g = painter.layout_job(job);
        tops.push(y);
        y += g.size().y;
        width = width.max(g.size().x);
        chunks.push(g);
    }
    TextCache { key, chunks, tops, height: y, width }
}
