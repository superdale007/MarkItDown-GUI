//! The main window: files on the left, the result in the middle and the
//! cleanup tool on the right.

use crate::cleanup::{self, CleanOptions, CleanReport, Preset, Reason};
use crate::converter::{self, Backend, ConvertSettings, Converted, Event, OcrMode};
use crate::theme::{self, Palette};
use crate::widgets::*;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Key, KeyboardShortcut, Layout, Margin, Modifiers,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Theme, Vec2,
};
use crate::textview::{self, TextCache};
use egui_commonmark::{CommonMarkCache, CommonMarkScrollOptions, CommonMarkViewer};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const MAX_WORKERS: usize = 3;
const SETTINGS_KEY: &str = "markdown-studio-settings";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutMode {
    BesideOriginal,
    Folder,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub clean: CleanOptions,
    pub out_mode: OutMode,
    pub out_folder: Option<PathBuf>,
    pub overwrite: bool,
    pub auto_save: bool,
    pub custom_cmd: String,
    pub keep_data_uris: bool,
    pub wrap: bool,
    pub ocr: OcrMode,
    /// Look for new versions on GitHub (published copies only).
    pub check_updates: bool,
    /// A version the person chose to skip ("v0.3.0").
    pub skip_update: String,
    /// The one-time "add to the Start menu" question has been answered.
    pub shortcut_offered: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            clean: CleanOptions::default(),
            out_mode: OutMode::BesideOriginal,
            out_folder: None,
            overwrite: false,
            auto_save: false,
            custom_cmd: String::new(),
            keep_data_uris: false,
            wrap: true,
            ocr: OcrMode::Auto,
            check_updates: true,
            skip_update: String::new(),
            shortcut_offered: false,
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Status {
    Queued,
    Converting,
    Done,
    Failed(String),
}

pub struct Doc {
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub sample: bool,
    pub status: Status,
    pub raw: String,
    pub cleaned: String,
    pub report: CleanReport,
    pub keep: HashSet<String>,
    pub words_before: usize,
    pub words_after: usize,
    pub saved_to: Option<PathBuf>,
    pub live: Arc<Mutex<Live>>,
    pub cancel: Arc<AtomicBool>,
    pub notices: Vec<String>,
    /// Bumped whenever the text changes, so views know to lay it out again.
    pub version: u64,
}

/// Progress of a running conversion, updated by the worker thread.
#[derive(Clone, Default)]
pub struct Live {
    pub fraction: Option<f32>,
    pub message: String,
    pub page: Option<u32>,
    pub pages: Option<u32>,
    pub started: Option<Instant>,
    pub notice: Option<String>,
}

impl Live {
    /// "about 3 min left", once there's enough to estimate from.
    pub fn eta(&self) -> Option<String> {
        let f = self.fraction?;
        let secs = self.started?.elapsed().as_secs_f32();
        if f < 0.03 || secs < 3.0 || f >= 0.999 {
            return None;
        }
        Some(format!("about {} left", fmt_duration(secs * (1.0 - f) / f)))
    }
    pub fn elapsed(&self) -> Option<String> {
        self.started.map(|s| fmt_duration(s.elapsed().as_secs_f32()))
    }
}

pub fn fmt_duration(secs: f32) -> String {
    let s = secs.round() as u64;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    }
}

impl Doc {
    fn new(id: u64, path: PathBuf) -> Self {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = converter::ext(&path).unwrap_or_default();
        Self {
            id,
            path,
            name,
            ext,
            sample: false,
            status: Status::Queued,
            raw: String::new(),
            cleaned: String::new(),
            report: CleanReport::default(),
            keep: HashSet::new(),
            words_before: 0,
            words_after: 0,
            saved_to: None,
            live: Arc::new(Mutex::new(Live::default())),
            cancel: Arc::new(AtomicBool::new(false)),
            notices: Vec::new(),
            version: 0,
        }
    }

    fn reclean(&mut self, o: &CleanOptions) {
        self.version += 1;
        let (out, report) = cleanup::clean(&self.raw, o, &self.keep);
        self.cleaned = out;
        self.report = report;
        self.words_before = self.raw.split_whitespace().count();
        self.words_after = self.cleaned.split_whitespace().count();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Preview,
    Markdown,
    Original,
    Changes,
}

enum BackendState {
    Detecting,
    Ready(Backend),
    Missing,
}

struct Job {
    id: u64,
    path: PathBuf,
    backend: Option<Backend>,
    settings: ConvertSettings,
    live: Arc<Mutex<Live>>,
    cancel: Arc<AtomicBool>,
}

struct Queue {
    jobs: Mutex<VecDeque<Job>>,
    workers: AtomicUsize,
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Info,
    Good,
    Bad,
}

pub struct ScreenshotPlan {
    pub path: PathBuf,
    pub frames: u32,
    pub wait: u32,
    pub tab: Option<String>,
    pub requested: bool,
    pub done: Arc<AtomicBool>,
}

pub struct App {
    s: Settings,
    docs: Vec<Doc>,
    selected: Option<u64>,
    tab: Tab,
    next_id: u64,
    backend: BackendState,
    backend_rx: Option<Receiver<Option<Backend>>>,
    queue: Arc<Queue>,
    tx: Sender<(u64, Result<Converted, String>)>,
    rx: Receiver<(u64, Result<Converted, String>)>,
    md_cache: CommonMarkCache,
    message: Option<(String, Tone)>,
    show_settings: bool,
    show_about: bool,
    show_rules_help: bool,
    shot: Option<ScreenshotPlan>,
    applied_dark: Option<bool>,
    ocr_install: Option<Receiver<Result<(), String>>>,
    text_cache: Option<TextCache>,
    update: crate::update::UpdateRef,
    last_update_check: Option<Instant>,
    update_later: bool,
    shortcut_offer_open: bool,
    shortcut_forced: bool,
    shortcut_job: Option<Receiver<Result<String, String>>>,
    shortcut_msg: Option<(bool, String)>,
    frame_count: u64,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        shot: Option<ScreenshotPlan>,
        sample: bool,
        files: Vec<PathBuf>,
    ) -> Self {
        theme::install(&cc.egui_ctx);
        let s: Settings = cc
            .storage
            .and_then(|st| eframe::get_value(st, SETTINGS_KEY))
            .unwrap_or_default();
        let (tx, rx) = channel();
        let mut app = Self {
            s,
            docs: Vec::new(),
            selected: None,
            tab: Tab::Preview,
            next_id: 1,
            backend: BackendState::Detecting,
            backend_rx: None,
            queue: Arc::new(Queue { jobs: Mutex::new(VecDeque::new()), workers: AtomicUsize::new(0) }),
            tx,
            rx,
            md_cache: CommonMarkCache::default(),
            message: None,
            show_settings: false,
            show_about: false,
            show_rules_help: false,
            shot,
            applied_dark: None,
            ocr_install: None,
            text_cache: None,
            update: Default::default(),
            last_update_check: None,
            update_later: false,
            shortcut_offer_open: false,
            shortcut_forced: false,
            shortcut_job: None,
            shortcut_msg: None,
            frame_count: 0,
        };
        app.detect_backend(&cc.egui_ctx);
        if sample {
            app.add_sample();
        }
        if !files.is_empty() {
            app.add_paths(files, &cc.egui_ctx);
        }
        if let Some(t) = app.shot.as_ref().and_then(|s| s.tab.as_deref()) {
            app.tab = match t {
                "markdown" => Tab::Markdown,
                "original" => Tab::Original,
                "changes" => Tab::Changes,
                _ => Tab::Preview,
            };
        }
        app
    }

    /// Test option: pretend GitHub has a newer version, to show the update pop-up.
    pub fn fake_update(&mut self) {
        let mut u = self.update.lock().unwrap();
        u.checked = true;
        u.newer = true;
        u.latest = Some(crate::update::Release {
            tag: "v0.2.0".into(),
            version: (0, 2, 0),
            notes: "- Example release notes: what's new in this version\n- Shown from the GitHub release description".into(),
            page: String::new(),
            asset_url: Some(String::new()),
            asset_size: 0,
            sums_url: None,
        });
    }

    /// Test option: show the Start menu question straight away.
    pub fn offer_start_menu(&mut self) {
        self.shortcut_offer_open = true;
        self.shortcut_forced = true;
    }

    pub fn open_about(&mut self) {
        self.show_about = true;
    }

    pub fn open_settings(&mut self) {
        self.show_settings = true;
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.s.dark = dark;
    }

    fn detect_backend(&mut self, ctx: &egui::Context) {
        let (btx, brx) = channel();
        let custom = self.s.custom_cmd.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = btx.send(converter::detect(&custom));
            ctx.request_repaint();
        });
        self.backend = BackendState::Detecting;
        self.backend_rx = Some(brx);
    }

    fn say(&mut self, text: impl Into<String>, tone: Tone) {
        self.message = Some((text.into(), tone));
    }

    // ---------- files ----------

    fn add_paths(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let mut added = Vec::new();
        let mut skipped = 0;
        for p in paths {
            if p.is_dir() {
                let mut found = Vec::new();
                collect_folder(&p, &mut found, 0);
                for f in found {
                    if !self.push_doc(f, &mut added) {
                        skipped += 1;
                    }
                }
            } else if !self.push_doc(p, &mut added) {
                skipped += 1;
            }
        }
        if added.is_empty() {
            if skipped > 0 {
                self.say("Those files are already in the list.", Tone::Info);
            } else {
                self.say("No documents found there.", Tone::Info);
            }
            return;
        }
        if self.selected.is_none() || self.selected_is_sample() {
            self.selected = added.first().copied();
        }
        let n = added.len();
        self.convert_ids(added, ctx);
        self.say(format!("Added {n} file{}. Converting…", plural(n)), Tone::Info);
    }

    fn selected_is_sample(&self) -> bool {
        self.selected
            .and_then(|id| self.docs.iter().find(|d| d.id == id))
            .is_some_and(|d| d.sample)
    }

    fn push_doc(&mut self, path: PathBuf, added: &mut Vec<u64>) -> bool {
        if self.docs.iter().any(|d| d.path == path && !d.sample) {
            return false;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.docs.push(Doc::new(id, path));
        added.push(id);
        true
    }

    fn add_sample(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let mut d = Doc::new(id, PathBuf::from("Sample quarterly report.pdf"));
        d.sample = true;
        d.raw = SAMPLE.to_string();
        d.status = Status::Done;
        d.reclean(&self.s.clean);
        self.docs.push(d);
        self.selected = Some(id);
        self.say("Loaded a sample PDF conversion. Try switching cleanup options on and off.", Tone::Info);
    }

    fn convert_ids(&mut self, ids: Vec<u64>, ctx: &egui::Context) {
        let backend = match &self.backend {
            BackendState::Ready(b) => Some(b.clone()),
            _ => None,
        };
        // Still looking for MarkItDown: leave the files queued; they start when it's found.
        let detecting = matches!(self.backend, BackendState::Detecting);
        let settings = ConvertSettings { keep_data_uris: self.s.keep_data_uris, ocr: self.s.ocr };
        let mut jobs = self.queue.jobs.lock().expect("queue");
        for id in ids {
            let Some(d) = self.docs.iter_mut().find(|d| d.id == id) else { continue };
            if d.sample {
                continue;
            }
            d.status = Status::Queued;
            d.cancel = Arc::new(AtomicBool::new(false));
            d.live = Arc::new(Mutex::new(Live::default()));
            d.notices.clear();
            if detecting {
                continue;
            }
            jobs.push_back(Job {
                id,
                path: d.path.clone(),
                backend: backend.clone(),
                settings: settings.clone(),
                live: d.live.clone(),
                cancel: d.cancel.clone(),
            });
        }
        // Start workers while holding the lock, so a finishing worker can't miss a job.
        while self.queue.workers.load(Ordering::SeqCst) < MAX_WORKERS
            && self.queue.workers.load(Ordering::SeqCst) < jobs.len()
        {
            self.queue.workers.fetch_add(1, Ordering::SeqCst);
            let q = self.queue.clone();
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || worker(q, tx, ctx));
        }
    }

    fn cancel_doc(&mut self, id: u64) {
        let mut jobs = self.queue.jobs.lock().expect("queue");
        let queued = jobs.iter().any(|j| j.id == id);
        jobs.retain(|j| j.id != id);
        drop(jobs);
        if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
            d.cancel.store(true, Ordering::SeqCst);
            if queued || d.status == Status::Queued {
                d.status = Status::Failed(converter::CANCELLED.into());
            }
        }
        self.say("Cancelled.", Tone::Info);
    }

    /// Average progress of the files being converted, if any report it.
    fn overall_progress(&self) -> Option<f32> {
        let mut sum = 0.0;
        let mut n = 0;
        for d in self.docs.iter().filter(|d| matches!(d.status, Status::Queued | Status::Converting)) {
            n += 1;
            if d.status == Status::Converting {
                sum += d.live.lock().ok().and_then(|l| l.fraction).unwrap_or(0.0);
            }
        }
        (n > 0).then(|| sum / n as f32)
    }

    fn converting(&self) -> bool {
        self.docs.iter().any(|d| matches!(d.status, Status::Queued | Status::Converting))
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.backend_rx {
            if let Ok(found) = rx.try_recv() {
                self.backend = match found {
                    Some(b) => BackendState::Ready(b),
                    None => BackendState::Missing,
                };
                self.backend_rx = None;
                // Files added while detecting (or that failed without MarkItDown) start now.
                let waiting: Vec<u64> = {
                    let jobs = self.queue.jobs.lock().expect("queue");
                    self.docs
                        .iter()
                        .filter(|d| !d.sample)
                        .filter(|d| {
                            (d.status == Status::Queued && !jobs.iter().any(|j| j.id == d.id))
                                || (matches!(d.status, Status::Failed(_))
                                    && matches!(self.backend, BackendState::Ready(_)))
                        })
                        .map(|d| d.id)
                        .collect()
                };
                if !waiting.is_empty() {
                    self.convert_ids(waiting, ctx);
                }
            }
        }
        if let Some(rx) = &self.ocr_install {
            if let Ok(res) = rx.try_recv() {
                self.ocr_install = None;
                match res {
                    Ok(()) => self.say("RapidOCR installed. Scanned pages will now be read on this computer.", Tone::Good),
                    Err(e) => self.say(format!("Couldn't install RapidOCR: {e}"), Tone::Bad),
                }
                self.detect_backend(ctx);
            }
        }
        // Mark jobs that a worker has picked up.
        if !matches!(self.backend, BackendState::Detecting) {
            let jobs = self.queue.jobs.lock().expect("queue");
            let queued: HashSet<u64> = jobs.iter().map(|j| j.id).collect();
            for d in self.docs.iter_mut() {
                if d.status == Status::Queued && !queued.contains(&d.id) {
                    d.status = Status::Converting;
                }
            }
        }
        let mut finished = Vec::new();
        while let Ok(item) = self.rx.try_recv() {
            finished.push(item);
        }
        let any_finished = !finished.is_empty();
        for (id, res) in finished {
            let o = self.s.clean.clone();
            let auto = self.s.auto_save;
            let Some(d) = self.docs.iter_mut().find(|d| d.id == id) else { continue };
            match res {
                Ok(Converted { text, notices }) => {
                    d.raw = text;
                    d.notices = notices;
                    d.status = Status::Done;
                    d.reclean(&o);
                    if auto {
                        if let Err(e) = self.save_doc(id) {
                            self.say(e, Tone::Bad);
                        }
                    }
                }
                Err(e) => d.status = Status::Failed(e),
            }
        }
        if any_finished && !self.converting() {
            let ok = self.docs.iter().filter(|d| d.status == Status::Done && !d.sample).count();
            let bad = self.docs.iter().filter(|d| matches!(d.status, Status::Failed(_))).count();
            if bad > 0 {
                self.say(format!("Finished: {ok} converted, {bad} failed."), Tone::Bad);
            } else {
                self.say(format!("All done: {ok} file{} converted.", plural(ok)), Tone::Good);
            }
        }
        if self.converting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn reclean_all(&mut self) {
        let o = self.s.clean.clone();
        for d in self.docs.iter_mut().filter(|d| d.status == Status::Done) {
            d.reclean(&o);
        }
    }

    fn output_path(&self, d: &Doc) -> Option<PathBuf> {
        let folder = match self.s.out_mode {
            OutMode::Folder => self.s.out_folder.clone()?,
            OutMode::BesideOriginal => {
                if d.sample {
                    return None;
                }
                d.path.parent()?.to_path_buf()
            }
        };
        let stem = d.path.file_stem()?.to_string_lossy().into_owned();
        let mut p = folder.join(format!("{stem}.md"));
        if p == d.path {
            p = folder.join(format!("{stem}.clean.md"));
        }
        if !self.s.overwrite && d.saved_to.as_ref() != Some(&p) {
            let base = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let mut n = 2;
            while p.exists() && d.saved_to.as_ref() != Some(&p) {
                p = folder.join(format!("{base} ({n}).md"));
                n += 1;
            }
        }
        Some(p)
    }

    fn save_doc(&mut self, id: u64) -> Result<PathBuf, String> {
        let Some(d) = self.docs.iter().find(|d| d.id == id) else { return Err("No file".into()) };
        if d.status != Status::Done {
            return Err(format!("{} isn't converted yet.", d.name));
        }
        let path = match self.output_path(d) {
            Some(p) => p,
            None => {
                let stem = file_stem(&d.path);
                match rfd::FileDialog::new()
                    .set_file_name(format!("{stem}.md"))
                    .add_filter("Markdown", &["md"])
                    .save_file()
                {
                    Some(p) => p,
                    None => return Err("Save cancelled.".into()),
                }
            }
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&path, &d.cleaned).map_err(|e| format!("Couldn't save {}: {e}", path.display()))?;
        if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
            d.saved_to = Some(path.clone());
        }
        Ok(path)
    }

    fn save_as(&mut self, id: u64) {
        let Some(d) = self.docs.iter().find(|d| d.id == id) else { return };
        let mut dlg = rfd::FileDialog::new()
            .set_file_name(format!("{}.md", file_stem(&d.path)))
            .add_filter("Markdown", &["md"]);
        if let Some(dir) = d.path.parent().filter(|p| p.is_dir()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(p) = dlg.save_file() {
            match std::fs::write(&p, &d.cleaned) {
                Ok(()) => {
                    if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
                        d.saved_to = Some(p.clone());
                    }
                    self.say(format!("Saved {}", p.display()), Tone::Good);
                }
                Err(e) => self.say(format!("Couldn't save: {e}"), Tone::Bad),
            }
        }
    }

    fn save_selected(&mut self) {
        if let Some(id) = self.selected {
            match self.save_doc(id) {
                Ok(path) => self.say(format!("Saved {}", path.display()), Tone::Good),
                Err(e) => self.say(e, Tone::Bad),
            }
        }
    }

    fn save_all(&mut self) {
        if self.s.out_mode == OutMode::Folder && self.s.out_folder.is_none() {
            match rfd::FileDialog::new().pick_folder() {
                Some(f) => self.s.out_folder = Some(f),
                None => return,
            }
        }
        let ids: Vec<u64> = self.docs.iter().filter(|d| d.status == Status::Done).map(|d| d.id).collect();
        let (mut ok, mut bad) = (0, 0);
        for id in ids {
            match self.save_doc(id) {
                Ok(_) => ok += 1,
                Err(_) => bad += 1,
            }
        }
        if bad == 0 {
            self.say(format!("Saved {ok} Markdown file{}.", plural(ok)), Tone::Good);
        } else {
            self.say(format!("Saved {ok}, {bad} not saved."), Tone::Bad);
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Documents", converter::SUPPORTED)
            .add_filter("All files", &["*"])
            .pick_files()
        {
            self.add_paths(files, ctx);
        }
    }

    fn pick_folder(&mut self, ctx: &egui::Context) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.add_paths(vec![dir], ctx);
        }
    }

    // ---------- UI ----------

    fn top_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            logo(ui, 32.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Markdown Studio").size(17.0).strong().color(p.text));
                ui.label(RichText::new("Documents to clean Markdown").size(11.5).color(p.muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, "⚙", "Settings").clicked() {
                    self.show_settings = !self.show_settings;
                }
                let support = egui::Button::new(RichText::new("☕ Buy me a coffee").size(13.0).color(Color32::WHITE))
                    .fill(KOFI_COLOR)
                    .corner_radius(8)
                    .min_size(Vec2::new(0.0, 32.0));
                if ui.add(support).on_hover_text("About Markdown Studio and ways to support it").clicked() {
                    self.show_about = !self.show_about;
                }
                let theme_icon = if self.s.dark { "☀" } else { "🌙" };
                if icon_button(ui, theme_icon, "Switch light / dark").clicked() {
                    self.s.dark = !self.s.dark;
                }
                ui.add_space(4.0);
                let (dot, text, tip) = match &self.backend {
                    BackendState::Detecting => (p.warn, "Looking for MarkItDown…".to_string(), String::new()),
                    BackendState::Ready(b) => (
                        p.good,
                        format!("MarkItDown {} ready", b.version.trim_start_matches("markitdown").trim()),
                        format!("Using {}", b.describe()),
                    ),
                    BackendState::Missing => (
                        p.bad,
                        "MarkItDown not found".to_string(),
                        "Only plain-text files can be converted. Click for help.".into(),
                    ),
                };
                let r = chip(ui, &text, dot, p);
                let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                if r.clicked() {
                    self.show_settings = true;
                }
            });
        });
    }

    fn files_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        section_title(ui, "Files", p);
        // Drop zone
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 104.0), Sense::click());
        let fill = if hovering || resp.hovered() { p.accent_soft } else { p.card };
        ui.painter().rect_filled(rect, 12, fill);
        dashed_rect(ui.painter(), rect.shrink(1.0), if hovering || resp.hovered() { p.accent } else { p.border });
        let c = rect.center();
        ui.painter().text(c - Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, "⬇", FontId::proportional(24.0), p.accent);
        ui.painter().text(c + Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, "Drop files or folders here", FontId::proportional(14.0), p.text);
        ui.painter().text(c + Vec2::new(0.0, 28.0), Align2::CENTER_CENTER, "or click to browse", FontId::proportional(12.0), p.muted);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.pick_files(&ctx);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("📄 Add files").clicked() {
                self.pick_files(&ctx);
            }
            if ui.button("📁 Add folder").clicked() {
                self.pick_folder(&ctx);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.docs.is_empty()
                    && ui.add(egui::Button::new(RichText::new("Clear").color(p.muted)).frame(false)).clicked()
                {
                    self.docs.clear();
                    self.selected = None;
                    self.queue.jobs.lock().expect("queue").clear();
                }
            });
        });
        ui.add_space(6.0);

        // Bottom actions (laid out first so the list can take the rest).
        let done = self.docs.iter().filter(|d| d.status == Status::Done).count();
        let busy = self.converting();
        egui::Panel::bottom("files_actions")
            .frame(Frame::new().inner_margin(Margin { top: 10, ..Default::default() }))
            .show_separator_line(false)
            .show(ui, |ui| {
                let w = ui.available_width();
                let label = if busy { "Converting…" } else { "💾  Save all as Markdown" };
                let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
                    .fill(p.accent)
                    .corner_radius(10)
                    .min_size(Vec2::new(w, 38.0));
                if ui.add_enabled(done > 0 && !busy, btn).on_hover_text("Ctrl+Shift+S").clicked() {
                    self.save_all();
                }
                let where_ = match self.s.out_mode {
                    OutMode::BesideOriginal => "Saves next to each original".to_string(),
                    OutMode::Folder => match &self.s.out_folder {
                        Some(f) => format!("Saves to {}", short_path(f)),
                        None => "Choose an output folder in Settings".into(),
                    },
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(where_).size(11.5).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("Change").size(11.5).color(p.accent)).frame(false))
                            .clicked()
                        {
                            self.show_settings = true;
                        }
                    });
                });
            });

        let mut remove: Option<u64> = None;
        let mut retry: Option<u64> = None;
        let mut cancel: Option<u64> = None;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.docs.is_empty() {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No files yet").color(p.muted));
                });
            }
            for d in &self.docs {
                let selected = self.selected == Some(d.id);
                match file_card(ui, d, selected, p) {
                    CardAction::Select => self.selected = Some(d.id),
                    CardAction::Remove => remove = Some(d.id),
                    CardAction::Retry => retry = Some(d.id),
                    CardAction::Cancel => cancel = Some(d.id),
                    CardAction::None => {}
                }
            }
        });
        if let Some(id) = remove {
            self.docs.retain(|d| d.id != id);
            self.queue.jobs.lock().expect("queue").retain(|j| j.id != id);
            if self.selected == Some(id) {
                self.selected = self.docs.first().map(|d| d.id);
            }
        }
        if let Some(id) = cancel {
            self.cancel_doc(id);
        }
        if let Some(id) = retry {
            self.selected = Some(id);
            self.convert_ids(vec![id], &ctx);
        }
    }

    fn cleanup_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let before = self.s.clean.clone();
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, "Cleanup", p);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle(ui, &mut self.s.clean.enabled).on_hover_text("Turn the whole cleanup on or off");
                });
            });
            ui.label(
                RichText::new("Runs after MarkItDown, as a post-process. Changes apply instantly to every file.")
                    .size(11.5)
                    .color(p.muted),
            );
            ui.add_space(6.0);

            // Presets as a segmented control.
            let current = self.s.clean.matching_preset();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let w = ((ui.available_width() - 12.0) / 4.0).floor();
                for pr in Preset::ALL {
                    let on = current == Some(pr);
                    let b = egui::Button::new(
                        RichText::new(pr.label()).size(12.5).color(if on { Color32::WHITE } else { p.text }),
                    )
                    .fill(if on { p.accent } else { p.card })
                    .corner_radius(8)
                    .min_size(Vec2::new(w, 28.0));
                    if ui.add(b).on_hover_text(pr.hint()).clicked() {
                        let rules = std::mem::take(&mut self.s.clean.custom_rules);
                        self.s.clean = CleanOptions::preset(pr);
                        self.s.clean.custom_rules = rules;
                    }
                }
            });
            let hint = match current {
                Some(pr) => pr.hint(),
                None => "Custom mix of options",
            };
            ui.label(RichText::new(hint).size(11.5).color(p.muted));
            ui.add_space(8.0);

            let enabled = self.s.clean.enabled;
            let show_help = &mut self.show_rules_help;
            let o = &mut self.s.clean;
            ui.add_enabled_ui(enabled, |ui| {
                group(ui, "REMOVE NOISE", p, |ui| {
                    option_row(ui, &mut o.headers_footers, "Headers & footers", "Lines repeated at the top or bottom of most pages", p);
                    option_row(ui, &mut o.page_numbers, "Page numbers", "\"Page 3 of 10\", \"- 3 -\", lone numbers at page edges", p);
                    option_row(ui, &mut o.repeated_lines, "Repeated lines", "Short lines that appear again and again", p);
                    if o.repeated_lines {
                        ui.horizontal(|ui| {
                            ui.add_space(44.0);
                            ui.label(RichText::new("when seen at least").size(12.0).color(p.muted));
                            ui.add(egui::DragValue::new(&mut o.min_repeats).range(2..=20).suffix(" times"));
                        });
                    }
                    option_row(ui, &mut o.toc_leaders, "Contents dot leaders", "\"Introduction ........ 4\"", p);
                    option_row(ui, &mut o.images, "Images", "Picture links and embedded image data", p);
                });
                group(ui, "TIDY TEXT", p, |ui| {
                    option_row(ui, &mut o.join_lines, "Join broken lines", "Rejoin sentences split across lines", p);
                    option_row(ui, &mut o.fix_hyphenation, "Fix split words", "\"exam-\" + \"ple\" becomes \"example\"", p);
                    option_row(ui, &mut o.bullets, "Tidy bullets", "Turn •, ▪, ► into Markdown lists", p);
                    option_row(ui, &mut o.caps_headings, "CAPITALS to headings", "Short standalone ALL-CAPS lines become ## headings", p);
                    option_row(ui, &mut o.collapse_blank, "Squeeze blank lines", "At most one empty line in a row", p);
                    option_row(ui, &mut o.trim_spaces, "Trim trailing spaces", "Remove invisible spaces at line ends", p);
                    option_row(ui, &mut o.page_dividers, "Mark page breaks", "Put a --- divider where pages ended", p);
                });
                group(ui, "CUSTOM REMOVAL", p, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Remove lines containing…").size(12.5).color(p.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("?").size(12.0)).small()).on_hover_text("How rules work").clicked() {
                                *show_help = !*show_help;
                            }
                        });
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut o.custom_rules)
                            .hint_text("CONFIDENTIAL\nPrinted on\n/^Draft \\d+$/")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    if *show_help {
                        ui.label(
                            RichText::new(
                                "One rule per line. Plain text removes any line that contains it (capital letters don't matter). \
                                 Wrap a rule in slashes, like /^Chapter \\d+$/, to use a regular expression.",
                            )
                            .size(11.5)
                            .color(p.muted),
                        );
                    }
                });
            });

            // What the cleanup did to the selected file.
            if let Some(d) = self.selected.and_then(|id| self.docs.iter().find(|d| d.id == id)) {
                if d.status == Status::Done {
                    group(ui, "THIS FILE", p, |ui| report_rows(ui, &d.report, p));
                }
            }
        });
        if self.s.clean != before {
            self.reclean_all();
        }
    }

    fn central(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        let Some(id) = self.selected.filter(|id| self.docs.iter().any(|d| d.id == *id)) else {
            match empty_state(ui, p) {
                Some(EmptyAction::Browse) => self.pick_files(&ctx),
                Some(EmptyAction::Sample) => self.add_sample(),
                None => {}
            }
            return;
        };
        let idx = self.docs.iter().position(|d| d.id == id).expect("doc");

        // Header: name, stats and actions.
        let mut action: Option<&'static str> = None;
        {
            let d = &self.docs[idx];
            ui.horizontal(|ui| {
                ext_badge(ui, &d.ext, 42.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(&d.name).size(17.0).strong().color(p.text));
                    let sub = match &d.status {
                        Status::Done => {
                            let mut s = format!("{} words  ·  {} noise lines removed", d.words_after, d.report.removed.len());
                            if d.report.pages > 1 {
                                s.push_str(&format!("  ·  {} pages", d.report.pages));
                            }
                            if let Some(sv) = &d.saved_to {
                                s.push_str(&format!(
                                    "  ·  saved as {}",
                                    sv.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                                ));
                            }
                            s
                        }
                        Status::Queued => "Waiting to convert…".into(),
                        Status::Converting => "Converting with MarkItDown…".into(),
                        Status::Failed(_) => "Conversion failed".into(),
                    };
                    ui.label(RichText::new(sub).size(12.0).color(p.muted));
                });
                if d.status == Status::Done {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = egui::Button::new(RichText::new("💾 Save .md").strong().color(Color32::WHITE))
                            .fill(p.accent)
                            .corner_radius(8)
                            .min_size(Vec2::new(0.0, 32.0));
                        if ui.add(b).on_hover_text("Ctrl+S").clicked() {
                            action = Some("save");
                        }
                        if ui.add(egui::Button::new("Save as…").min_size(Vec2::new(0.0, 32.0))).clicked() {
                            action = Some("save_as");
                        }
                        if ui
                            .add(egui::Button::new("📋 Copy").min_size(Vec2::new(0.0, 32.0)))
                            .on_hover_text("Copy the cleaned Markdown")
                            .clicked()
                        {
                            action = Some("copy");
                        }
                    });
                }
            });
        }
        match action {
            Some("save") => self.save_selected(),
            Some("save_as") => self.save_as(id),
            Some("copy") => {
                ctx.copy_text(self.docs[idx].cleaned.clone());
                self.say("Copied the Markdown to the clipboard.", Tone::Good);
            }
            _ => {}
        }
        ui.add_space(8.0);

        match self.docs[idx].status.clone() {
            st @ (Status::Queued | Status::Converting) => {
                let live = self.docs[idx].live.lock().map(|l| l.clone()).unwrap_or_default();
                let is_pdf = self.docs[idx].ext == "pdf";
                ui.add_space(40.0);
                let mut cancel = false;
                Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(14)
                    .inner_margin(Margin::same(22))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 10.0;
                        let title = if st == Status::Queued {
                            "Waiting for a free slot…".to_string()
                        } else if live.message.is_empty() {
                            "Converting with MarkItDown…".to_string()
                        } else {
                            format!("{}…", live.message.trim_end_matches('…'))
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(title).size(16.0).strong().color(p.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Some(f) = live.fraction {
                                    ui.label(RichText::new(format!("{:.0}%", f * 100.0)).size(16.0).strong().color(p.accent));
                                }
                            });
                        });
                        progress_bar(ui, if st == Status::Queued { Some(0.0) } else { live.fraction }, 10.0, p);
                        let mut bits: Vec<String> = Vec::new();
                        if live.message.to_lowercase().contains("page") {
                            // The title already says which page.
                        } else if let (Some(pg), Some(n)) = (live.page, live.pages) {
                            bits.push(format!("Page {pg} of {n}"));
                        } else if let Some(n) = live.pages {
                            bits.push(format!("{n} pages"));
                        }
                        if let Some(e) = live.elapsed() {
                            bits.push(format!("{e} so far"));
                        }
                        match live.eta() {
                            Some(eta) => bits.push(eta),
                            None if st == Status::Converting && live.fraction.is_some() => {
                                bits.push("estimating time left…".into())
                            }
                            None if st == Status::Converting && is_pdf => bits.push("getting ready…".into()),
                            None if st == Status::Converting => {
                                bits.push("this file type doesn't report pages, so no time estimate".into())
                            }
                            None => {}
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(bits.join("  ·  ")).size(12.5).color(p.muted));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                cancel = ui.button("✖ Cancel").on_hover_text("Stop converting this file").clicked();
                            });
                        });
                        if let Some(n) = &live.notice {
                            ui.label(RichText::new(format!("ℹ {n}")).size(12.0).color(p.warn));
                        }
                        ui.label(
                            RichText::new("🔒 Runs on this computer. Nothing is uploaded.")
                                .size(11.5)
                                .color(p.muted),
                        );
                    });
                if cancel {
                    self.cancel_doc(id);
                }
                return;
            }
            Status::Failed(e) if e == converter::CANCELLED => {
                ui.add_space(30.0);
                let mut retry = false;
                Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(12)
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Conversion cancelled").strong().color(p.text));
                        ui.add_space(8.0);
                        retry = ui.button("Convert again").clicked();
                    });
                if retry {
                    self.convert_ids(vec![id], &ctx);
                }
                return;
            }
            Status::Failed(e) => {
                ui.add_space(30.0);
                let mut retry = false;
                Frame::new()
                    .fill(p.bad.gamma_multiply(0.12))
                    .stroke(Stroke::new(1.0, p.bad.gamma_multiply(0.5)))
                    .corner_radius(12)
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("⚠  This file couldn't be converted").strong().color(p.bad));
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).color(p.text));
                        ui.add_space(8.0);
                        retry = ui.button("Try again").clicked();
                    });
                if retry {
                    self.convert_ids(vec![id], &ctx);
                }
                return;
            }
            Status::Done => {}
        }

        // Notes from the converter (scanned pages, OCR used...).
        for n in self.docs[idx].notices.clone() {
            let warn = n.contains("Install");
            let col = if warn { p.warn } else { p.good };
            let mut open_settings = false;
            Frame::new()
                .fill(col.gamma_multiply(0.12))
                .stroke(Stroke::new(1.0, col.gamma_multiply(0.45)))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(if warn { "⚠" } else { "✔" }).color(col));
                        ui.label(RichText::new(&n).size(12.5).color(p.text));
                        if warn && ui.small_button("Open Settings").clicked() {
                            open_settings = true;
                        }
                    });
                });
            if open_settings {
                self.show_settings = true;
            }
            ui.add_space(6.0);
        }

        // Tabs
        let removed = self.docs[idx].report.removed.len();
        ui.horizontal(|ui| {
            let tabs = [
                (Tab::Preview, "Preview".to_string()),
                (Tab::Markdown, "Markdown".to_string()),
                (Tab::Original, "Before cleanup".to_string()),
                (Tab::Changes, format!("Removed ({removed})")),
            ];
            Frame::new().fill(p.card).corner_radius(10).inner_margin(Margin::same(3)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (t, label) in tabs {
                        let on = self.tab == t;
                        let b = egui::Button::new(RichText::new(label).size(13.0).color(if on { p.text } else { p.muted }))
                            .fill(if on { p.panel } else { Color32::TRANSPARENT })
                            .stroke(if on { Stroke::new(1.0, p.border) } else { Stroke::NONE })
                            .corner_radius(8)
                            .min_size(Vec2::new(0.0, 28.0));
                        if ui.add(b).clicked() {
                            self.tab = t;
                        }
                    }
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if matches!(self.tab, Tab::Markdown | Tab::Original) {
                    ui.checkbox(&mut self.s.wrap, "Wrap lines");
                }
            });
        });
        ui.add_space(6.0);

        let tab = self.tab;
        let wrap = self.s.wrap;
        let mut restore: Option<String> = None;
        let mut unrestore: Option<String> = None;
        Frame::new()
            .fill(p.code_bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(12)
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let d = &self.docs[idx];
                match tab {
                    Tab::Preview => {
                        // Only the visible part of the document is drawn each frame.
                        CommonMarkViewer::new().show_scrollable(
                            egui::Id::unique(("preview", id, d.version)),
                            ui,
                            &mut self.md_cache,
                            &CommonMarkScrollOptions::default().viewport_cache(true),
                            &d.cleaned,
                        );
                    }
                    Tab::Markdown => {
                        textview::show(ui, &mut self.text_cache, id, d.version, false, &d.cleaned, wrap, p.text)
                    }
                    Tab::Original => {
                        textview::show(ui, &mut self.text_cache, id, d.version, true, &d.raw, wrap, p.text)
                    }
                    Tab::Changes => changes_view(ui, d, p, &mut restore, &mut unrestore),
                }
            });
        if restore.is_some() || unrestore.is_some() {
            let o = self.s.clean.clone();
            let d = &mut self.docs[idx];
            if let Some(line) = restore {
                d.keep.insert(line);
            }
            if let Some(line) = unrestore {
                d.keep.remove(&line);
            }
            d.reclean(&o);
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            if self.converting() {
                ui.add(egui::Spinner::new().size(12.0).color(p.accent));
            }
            let (m, c) = match &self.message {
                Some((m, tone)) => (
                    m.clone(),
                    match tone {
                        Tone::Info => p.muted,
                        Tone::Good => p.good,
                        Tone::Bad => p.bad,
                    },
                ),
                None => ("Ready. Drop documents anywhere in the window.".to_string(), p.muted),
            };
            ui.label(RichText::new(m).size(12.0).color(c));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let real: Vec<&Doc> = self.docs.iter().filter(|d| !d.sample).collect();
                let done = real.iter().filter(|d| d.status == Status::Done).count();
                ui.label(RichText::new(format!("{done} of {} converted", real.len())).size(12.0).color(p.muted));
                if let Some(f) = self.overall_progress() {
                    ui.label(RichText::new(format!("{:.0}%", f * 100.0)).size(12.0).strong().color(p.accent));
                    ui.allocate_ui(Vec2::new(160.0, 14.0), |ui| progress_bar(ui, Some(f), 6.0, p));
                }
            });
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let mut open = self.show_settings;
        let mut redetect = false;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(470.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new("CONVERTER").size(11.5).strong().color(p.muted));
                match &self.backend {
                    BackendState::Ready(b) => {
                        ui.label(RichText::new(format!("✔ {} found", b.version)).color(p.good));
                        ui.label(RichText::new(b.describe()).size(11.5).monospace().color(p.muted));
                    }
                    BackendState::Detecting => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(14.0));
                            ui.label("Looking for MarkItDown…");
                        });
                    }
                    BackendState::Missing => {
                        ui.label(RichText::new("✖ MarkItDown wasn't found on this computer.").color(p.bad));
                        ui.label(
                            "Plain-text files still work. To convert Word, PDF, PowerPoint and more, install \
                             MarkItDown with Python by running this in a terminal, then press Look again:",
                        );
                        let cmd = "pip install \"markitdown[all]\"";
                        ui.horizontal(|ui| {
                            ui.code(cmd);
                            if ui.small_button("Copy").clicked() {
                                ui.ctx().copy_text(cmd.into());
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Custom command:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.s.custom_cmd)
                            .hint_text("optional, e.g. C:\\Tools\\markitdown.exe")
                            .desired_width(250.0),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.button("🔍 Look again").clicked() {
                        redetect = true;
                    }
                    ui.checkbox(&mut self.s.keep_data_uris, "Keep embedded image data");
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("SCANNED PAGES (OCR)").size(11.5).strong().color(p.muted));
                ui.label(
                    RichText::new("🔒 Everything runs on this computer. Nothing is sent to Microsoft or anyone else: cloud reading services and AI plugins stay switched off.")
                        .size(12.0)
                        .color(p.good),
                );
                ui.radio_value(&mut self.s.ocr, OcrMode::Auto, "Read scanned pages with OCR (pages with no text)");
                ui.radio_value(&mut self.s.ocr, OcrMode::Always, "Read every PDF page with OCR (for PDFs whose text comes out garbled)");
                ui.radio_value(&mut self.s.ocr, OcrMode::Off, "Don't use OCR");
                let (python, engine) = match &self.backend {
                    BackendState::Ready(b) => (b.python.clone(), b.ocr.clone()),
                    _ => (None, None),
                };
                match (&engine, &python) {
                    (Some(e), _) => {
                        ui.label(RichText::new(format!("✔ OCR reader ready: {e} (free, works offline)")).color(p.good));
                    }
                    (None, Some(py)) => {
                        ui.label(
                            RichText::new("No OCR reader installed yet. RapidOCR is free and open source, and reads pages offline (about 30 MB plus helpers).")
                                .size(12.0)
                                .color(p.text),
                        );
                        if self.ocr_install.is_some() {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(14.0));
                                ui.label("Installing RapidOCR… this can take a few minutes.");
                            });
                        } else if ui.button("⬇ Install free OCR reader (RapidOCR)").clicked() {
                            let (tx, rx) = channel();
                            let py = py.clone();
                            let c = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let _ = tx.send(converter::install_ocr(&py));
                                c.request_repaint();
                            });
                            self.ocr_install = Some(rx);
                        }
                    }
                    (None, None) => {
                        ui.label(
                            RichText::new("OCR and page progress need MarkItDown's Python, which wasn't found. Only the plain markitdown command is in use.")
                                .size(12.0)
                                .color(p.muted),
                        );
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                let menu = crate::shortcut::menu_name();
                ui.label(RichText::new(menu.to_uppercase()).size(11.5).strong().color(p.muted));
                self.shortcut_controls(ui, p);
                ui.checkbox(&mut self.s.check_updates, "Check for new versions automatically and tell me when one is ready");
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("SAVING").size(11.5).strong().color(p.muted));
                ui.radio_value(&mut self.s.out_mode, OutMode::BesideOriginal, "Next to each original file");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.s.out_mode, OutMode::Folder, "In one folder:");
                    let label = self.s.out_folder.as_deref().map(short_path).unwrap_or_else(|| "choose…".into());
                    if ui.button(format!("📁 {label}")).clicked() {
                        if let Some(f) = rfd::FileDialog::new().pick_folder() {
                            self.s.out_folder = Some(f);
                            self.s.out_mode = OutMode::Folder;
                        }
                    }
                });
                ui.checkbox(&mut self.s.overwrite, "Replace files that already exist (otherwise add a number)");
                ui.checkbox(&mut self.s.auto_save, "Save automatically when a conversion finishes");
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("LOOK").size(11.5).strong().color(p.muted));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.s.dark, true, "Dark");
                    ui.radio_value(&mut self.s.dark, false, "Light");
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("SUPPORT").size(11.5).strong().color(p.muted));
                ui.label(RichText::new("Markdown Studio is free. If it saves you time, a coffee (or a Red Bull) keeps it going.").size(12.0).color(p.text));
                ui.horizontal(|ui| support_buttons(ui));
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Shortcuts: Ctrl+O add files · Ctrl+S save · Ctrl+Shift+S save all")
                        .size(11.5)
                        .color(p.muted),
                );
            });
        self.show_settings = open;
        if redetect {
            self.detect_backend(ctx);
        }
    }

    fn about_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let mut open = self.show_about;
        egui::Window::new("About")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo(ui, 56.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("Markdown Studio").size(22.0).strong().color(p.text));
                        ui.label(RichText::new("by DDID · DaleDumbsITDown.com").size(14.0).color(p.accent));
                        ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).size(12.0).color(p.muted));
                    });
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Turns Word, PDF, PowerPoint, Excel, HTML and text files into clean Markdown. Microsoft's free MarkItDown does the converting; the cleanup tool removes headers, footers, page numbers and other noise.",
                    )
                    .color(p.text),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new("🔒 Everything happens on this computer. Your documents are never uploaded.")
                        .size(12.5)
                        .color(p.good),
                );
                ui.add_space(10.0);
                self.updates_section(ui, p);
                ui.add_space(10.0);
                ui.label(RichText::new("ENJOYING IT?").size(11.5).strong().color(p.muted));
                ui.label(
                    RichText::new("Markdown Studio is free. If it saves you time, you can buy me a coffee (or a Red Bull):")
                        .color(p.text),
                );
                ui.horizontal(|ui| support_buttons(ui));
                ui.add_space(6.0);
                if ui.link("🌐 Visit DaleDumbsITDown.com").clicked() {
                    open_url(SITE_URL);
                }
            });
        self.show_about = open;
    }

    // ---------- updates ----------

    /// Version, "Check for updates" and the result (in About).
    fn updates_section(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(RichText::new("VERSION & UPDATES").size(11.5).strong().color(p.muted));
        let repo = crate::update::repo();
        let up = self.update.lock().unwrap().clone();
        if repo.is_empty() {
            ui.label(
                RichText::new("This copy was built on this computer. Copies downloaded from the GitHub releases can update themselves from here.")
                    .size(12.0)
                    .color(p.muted),
            );
            return;
        }
        let mut check = false;
        let mut install = false;
        ui.horizontal(|ui| {
            if ui.add_enabled(!up.checking && !up.installing, egui::Button::new("⟳  Check for updates")).clicked() {
                check = true;
            }
            if up.checking {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new("Checking…").color(p.muted));
            }
        });
        if let Some(e) = &up.error {
            ui.label(RichText::new(e).size(12.0).color(p.warn));
        }
        if up.installed {
            ui.label(RichText::new("✔ The new version is installed. Restart Markdown Studio to use it.").color(p.good));
            if ui.button("Restart now").clicked() {
                crate::update::restart();
            }
        } else if let Some(rel) = &up.latest {
            if up.newer {
                ui.label(
                    RichText::new(format!("Version {} is available (you have {}).", rel.tag.trim_start_matches('v'), env!("CARGO_PKG_VERSION")))
                        .strong()
                        .color(p.accent),
                );
                if up.installing {
                    progress_bar(ui, Some(up.progress), 8.0, p);
                } else if rel.asset_url.is_some() && ui.button("⬇  Download and install").clicked() {
                    install = true;
                }
            } else if up.checked {
                ui.label(RichText::new(format!("✔ You have the latest version ({}).", env!("CARGO_PKG_VERSION"))).color(p.good));
            }
            if !rel.page.is_empty() && ui.link("Release page").clicked() {
                open_url(&rel.page);
            }
        }
        ui.checkbox(&mut self.s.check_updates, "Check for updates automatically");
        if check {
            self.update_later = false;
            self.s.skip_update.clear();
            crate::update::check(self.update.clone(), ui.ctx().clone());
        }
        if install {
            crate::update::install(self.update.clone(), ui.ctx().clone());
        }
    }

    /// Looks for a new version at start and every 12 hours, and shows the
    /// "update available" pop-up when there is one.
    fn update_popup(&mut self, ctx: &egui::Context, p: &Palette) {
        const RECHECK_SECS: u64 = 12 * 3600;
        let due = self.last_update_check.is_none_or(|t| t.elapsed().as_secs() >= RECHECK_SECS);
        if self.shot.is_none() && self.s.check_updates && !crate::update::repo().is_empty() && due && self.frame_count > 30 {
            self.last_update_check = Some(Instant::now());
            self.update_later = false;
            crate::update::check(self.update.clone(), ctx.clone());
        }
        let up = self.update.lock().unwrap().clone();
        let Some(rel) = up.latest.clone() else { return };
        if !up.newer || rel.tag == self.s.skip_update || self.update_later {
            return;
        }
        let ver = rel.tag.trim_start_matches(['v', 'V']).to_string();
        let (mut install, mut later, mut skip) = (false, false, false);
        egui::Window::new("Update available")
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                if up.installed {
                    ui.label(RichText::new(format!("✔ Version {ver} is installed.")).strong().color(p.good));
                    ui.label("Restart Markdown Studio to start using it. Your settings carry over.");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let b = egui::Button::new(RichText::new("Restart now").color(Color32::WHITE)).fill(p.accent);
                        if ui.add(b).clicked() {
                            crate::update::restart();
                        }
                        if ui.button("Later").clicked() {
                            later = true;
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    logo(ui, 40.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Markdown Studio {ver} is ready")).size(17.0).strong().color(p.text));
                        ui.label(RichText::new(format!("You have version {}.", env!("CARGO_PKG_VERSION"))).color(p.muted));
                    });
                });
                if !rel.notes.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("WHAT'S NEW").size(11.0).strong().color(p.muted));
                    ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                        let notes: String = rel.notes.chars().take(2000).collect();
                        ui.label(RichText::new(notes).size(12.5).color(p.text));
                    });
                }
                ui.add_space(8.0);
                if up.installing {
                    ui.label(RichText::new("Downloading and checking…").color(p.muted));
                    progress_bar(ui, Some(up.progress), 8.0, p);
                } else {
                    if let Some(e) = &up.error {
                        ui.label(RichText::new(e).color(p.warn));
                    }
                    ui.horizontal(|ui| {
                        if rel.asset_url.is_some() {
                            let b = egui::Button::new(RichText::new("⬇  Install now").color(Color32::WHITE)).fill(p.accent);
                            if ui.add(b).clicked() {
                                install = true;
                            }
                        } else if ui.button("Open the download page").clicked() {
                            open_url(&rel.page);
                        }
                        if ui.button("Remind me later").on_hover_text("Asks again next time Markdown Studio starts, or in 12 hours").clicked() {
                            later = true;
                        }
                        if ui
                            .button(RichText::new("Skip this version").color(p.muted))
                            .on_hover_text("Don't ask about this version again (you can still install it from About)")
                            .clicked()
                        {
                            skip = true;
                        }
                    });
                    ui.label(
                        RichText::new("The download's fingerprint is checked against the published one before anything is replaced.")
                            .size(11.5)
                            .color(p.muted),
                    );
                }
            });
        if install {
            crate::update::install(self.update.clone(), ctx.clone());
        }
        if later {
            self.update_later = true;
        }
        if skip {
            self.s.skip_update = rel.tag.clone();
        }
    }

    // ---------- Start menu ----------

    fn start_shortcut(&mut self, add: bool, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let r = if add {
                crate::shortcut::add().map(|_| crate::shortcut::added_message())
            } else {
                crate::shortcut::remove().map(|_| {
                    format!("Removed from the {}. The program itself is still where it was.", crate::shortcut::menu_name())
                })
            };
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.shortcut_job = Some(rx);
        self.shortcut_msg = None;
    }

    fn poll_shortcut(&mut self) {
        if let Some(rx) = &self.shortcut_job {
            if let Ok(r) = rx.try_recv() {
                self.shortcut_job = None;
                self.shortcut_msg = Some(match r {
                    Ok(m) => (true, m),
                    Err(e) => (false, format!("Couldn't do that: {e}")),
                });
            }
        }
    }

    /// Add / remove buttons and the result (in Settings).
    fn shortcut_controls(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.poll_shortcut();
        let menu = crate::shortcut::menu_name();
        let exists = crate::shortcut::exists();
        ui.horizontal(|ui| {
            if self.shortcut_job.is_some() {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(RichText::new("Working…").color(p.muted));
            } else if exists {
                ui.label(RichText::new(format!("✔ In the {menu}")).color(p.good));
                if ui.button("Update shortcut").on_hover_text("Point it at this copy of the program").clicked() {
                    self.start_shortcut(true, ui.ctx());
                }
                if ui.button("Remove").clicked() {
                    self.start_shortcut(false, ui.ctx());
                }
            } else if ui.button(format!("➕ Add Markdown Studio to the {menu}")).clicked() {
                self.start_shortcut(true, ui.ctx());
                self.s.shortcut_offered = true;
            }
        });
        if let Some((ok, m)) = &self.shortcut_msg {
            ui.label(RichText::new(m).size(12.0).color(if *ok { p.good } else { p.warn }));
        }
    }

    /// Once: offer a Start menu entry so the app can be found by searching.
    fn shortcut_offer(&mut self, ctx: &egui::Context, p: &Palette) {
        self.poll_shortcut();
        if !self.shortcut_offer_open {
            if self.shot.is_some()
                || self.s.shortcut_offered
                || self.frame_count < 30
                || !ctx.input(|i| i.focused)
                || crate::shortcut::exists()
            {
                return;
            }
            self.shortcut_offer_open = true;
        }
        let menu = crate::shortcut::menu_name();
        let mut close = false;
        let mut add = false;
        egui::Window::new(format!("Add Markdown Studio to the {menu}?"))
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                let why = if cfg!(windows) {
                    "Markdown Studio runs straight from its program file, so Windows search can't find it yet. A Start menu shortcut lets you open it like any other app."
                } else if cfg!(target_os = "macos") {
                    "Markdown Studio runs straight from its program file, so Launchpad and Spotlight can't find it yet. An entry in your Applications folder lets you open it like any other app."
                } else {
                    "Markdown Studio runs straight from its program file, so your app menu can't find it yet. A menu entry lets you open it like any other app."
                };
                ui.label(RichText::new(why).color(p.text));
                let exe = std::env::current_exe().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if exe.contains("downloads") || exe.contains("\\temp\\") || exe.contains("/tmp/") {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Tip: it's running from your Downloads folder. Move it to a permanent folder first (for example Documents), because the shortcut points to where it is now.")
                            .size(12.5)
                            .color(p.warn),
                    );
                }
                ui.add_space(8.0);
                let done = self.shortcut_msg.as_ref().is_some_and(|(ok, _)| *ok);
                ui.horizontal(|ui| {
                    if self.shortcut_job.is_some() {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(RichText::new("Adding…").color(p.muted));
                    } else if !done {
                        let b = egui::Button::new(RichText::new(format!("Add to the {menu}")).color(Color32::WHITE)).fill(p.accent);
                        if ui.add(b).clicked() {
                            add = true;
                        }
                        if ui.button("No thanks").clicked() {
                            close = true;
                        }
                    } else if ui.button("Close").clicked() {
                        close = true;
                    }
                });
                if let Some((ok, m)) = &self.shortcut_msg {
                    ui.label(RichText::new(m).size(12.0).color(if *ok { p.good } else { p.warn }));
                }
                ui.label(RichText::new("You can add or remove it any time in Settings.").size(11.5).color(p.muted));
            });
        if add {
            self.s.shortcut_offered = true;
            self.start_shortcut(true, ctx);
        }
        if close {
            self.s.shortcut_offered = true;
            self.shortcut_offer_open = false;
            self.shortcut_forced = false;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let open = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        let save_all = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
        if ctx.input_mut(|i| i.consume_shortcut(&save_all)) {
            self.save_all();
        } else if ctx.input_mut(|i| i.consume_shortcut(&save)) {
            self.save_selected();
        } else if ctx.input_mut(|i| i.consume_shortcut(&open)) {
            self.pick_files(ctx);
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(shot) = &self.shot else { return };
        ctx.request_repaint();
        if shot.done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Files given on the command line: wait (up to ~30 s) for them to finish converting.
        let busy = self.docs.iter().any(|d| matches!(d.status, Status::Queued | Status::Converting))
            || matches!(self.backend, BackendState::Detecting);
        let Some(shot) = &mut self.shot else { return };
        if shot.frames > 0 || (busy && shot.wait > 0) {
            shot.frames = shot.frames.saturating_sub(1);
            shot.wait = shot.wait.saturating_sub(1);
            return;
        }
        if !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let done = shot.done.clone();
            let repaint = ctx.clone();
            ctx.request_screenshot(move |img| {
                crate::save_png(&img, &path);
                done.store(true, Ordering::SeqCst);
                repaint.request_repaint();
            });
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.applied_dark != Some(self.s.dark) {
            ctx.set_theme(if self.s.dark { Theme::Dark } else { Theme::Light });
            self.applied_dark = Some(self.s.dark);
        }
        let p = theme::palette(self.s.dark);
        self.poll(&ctx);
        self.shortcuts(&ctx);
        self.screenshot_tick(&ctx);

        // Files dropped anywhere on the window.
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add_paths(dropped, &ctx);
        }

        let side = |fill| Frame::new().fill(fill).inner_margin(Margin::same(16)).stroke(Stroke::new(1.0, p.border));
        egui::Panel::top("top")
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, p.border)))
            .show_separator_line(false)
            .show(ui, |ui| self.top_bar(ui, &p));
        egui::Panel::bottom("status")
            .frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(16, 6)).stroke(Stroke::new(1.0, p.border)))
            .show_separator_line(false)
            .show(ui, |ui| self.status_bar(ui, &p));
        egui::Panel::left("files")
            .resizable(true)
            .default_size(290.0)
            .size_range(240.0..=460.0)
            .frame(side(p.panel))
            .show(ui, |ui| self.files_panel(ui, &p));
        egui::Panel::right("cleanup")
            .resizable(true)
            .default_size(310.0)
            .size_range(270.0..=440.0)
            .frame(side(p.panel))
            .show(ui, |ui| self.cleanup_panel(ui, &p));
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin::same(20)))
            .show(ui, |ui| self.central(ui, &p));

        if self.show_settings {
            self.settings_window(&ctx, &p);
        }
        if self.show_about {
            self.about_window(&ctx, &p);
        }
        self.frame_count += 1;
        self.update_popup(&ctx, &p);
        self.shortcut_offer(&ctx, &p);

        // Overlay while files are dragged over the window.
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let rect = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            painter.rect_filled(rect, 0, Color32::from_black_alpha(150));
            let inner = rect.shrink(30.0);
            painter.rect_stroke(inner, 18, Stroke::new(2.0, p.accent), StrokeKind::Inside);
            painter.text(inner.center(), Align2::CENTER_CENTER, "Drop to convert to Markdown", FontId::proportional(26.0), Color32::WHITE);
        }

        // Links clicked in the preview open in the default browser.
        let urls: Vec<String> = ctx.output_mut(|o| {
            let mut urls = Vec::new();
            o.commands.retain(|c| match c {
                egui::OutputCommand::OpenUrl(u) => {
                    urls.push(u.url.clone());
                    false
                }
                _ => true,
            });
            urls
        });
        for url in urls {
            open_url(&url);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.shot.is_none() {
            eframe::set_value(storage, SETTINGS_KEY, &self.s);
        }
    }
}

fn worker(q: Arc<Queue>, tx: Sender<(u64, Result<Converted, String>)>, ctx: egui::Context) {
    loop {
        let job = {
            let mut jobs = q.jobs.lock().expect("queue");
            match jobs.pop_front() {
                Some(j) => j,
                None => {
                    q.workers.fetch_sub(1, Ordering::SeqCst);
                    return;
                }
            }
        };
        if job.cancel.load(Ordering::SeqCst) {
            let _ = tx.send((job.id, Err(converter::CANCELLED.into())));
            continue;
        }
        if let Ok(mut l) = job.live.lock() {
            l.started = Some(Instant::now());
            l.message = "Starting MarkItDown".into();
        }
        ctx.request_repaint();
        let live = job.live.clone();
        let repaint = ctx.clone();
        let mut on_event = move |ev: Event| {
            if let Ok(mut l) = live.lock() {
                match ev {
                    Event::Progress { fraction, message, page, pages } => {
                        l.fraction = fraction;
                        if !message.is_empty() {
                            l.message = message;
                        }
                        l.page = page;
                        l.pages = pages.or(l.pages);
                    }
                    Event::Notice(n) => l.notice = Some(n),
                }
            }
            repaint.request_repaint();
        };
        let res = converter::convert(job.backend.as_ref(), &job.path, &job.settings, &job.cancel, &mut on_event);
        let _ = tx.send((job.id, res));
        ctx.request_repaint();
    }
}

fn collect_folder(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_folder(&p, out, depth + 1);
        } else if converter::is_supported(&p) && !is_own_output(&p) {
            out.push(p);
        }
    }
}

/// Markdown files this app saved earlier ("report.md" next to "report.pdf",
/// "notes.clean.md", "report (2).md") are skipped when adding a folder, so a
/// folder can be added again without picking up its own results. Other
/// Markdown files are added so they can be cleaned.
fn is_own_output(p: &Path) -> bool {
    let ext = converter::ext(p).unwrap_or_default();
    if ext != "md" && ext != "markdown" {
        return false;
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.to_lowercase().ends_with(".clean") {
        return true;
    }
    // Strip a " (2)" style number.
    let base = match stem.rfind(" (") {
        Some(i) if stem.ends_with(')') && stem[i + 2..stem.len() - 1].chars().all(|c| c.is_ascii_digit()) => &stem[..i],
        _ => stem.as_str(),
    };
    let Some(dir) = p.parent() else { return false };
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    entries.flatten().map(|e| e.path()).any(|q| {
        let qe = converter::ext(&q).unwrap_or_default();
        qe != "md"
            && qe != "markdown"
            && converter::is_supported(&q)
            && q.file_stem().is_some_and(|s| s.to_string_lossy() == base)
    })
}

/// Ways to support the app (same as the other DDID apps).
const PAYPAL_NAME: &str = "@dalemeredith";
const PAYPAL_URL: &str = "https://paypal.me/dalemeredith";
const KOFI_NAME: &str = "ko-fi.com/superdale";
const KOFI_URL: &str = "https://ko-fi.com/superdale";
const SITE_URL: &str = "https://daledumbsitdown.com";
const KOFI_COLOR: Color32 = Color32::from_rgb(0xC0, 0x3B, 0x5A);

/// PayPal and Ko-fi buttons, shown in About and Settings.
fn support_buttons(ui: &mut egui::Ui) {
    let paypal = egui::Button::new(RichText::new(format!("♥  PayPal  {PAYPAL_NAME}")).color(Color32::WHITE))
        .fill(Color32::from_rgb(0x00, 0x5E, 0xA6))
        .corner_radius(8)
        .min_size(Vec2::new(0.0, 32.0));
    if ui.add(paypal).on_hover_text(format!("Opens {PAYPAL_URL} in your browser")).clicked() {
        open_url(PAYPAL_URL);
    }
    let kofi = egui::Button::new(RichText::new(format!("☕  Ko-fi  {KOFI_NAME}")).color(Color32::WHITE))
        .fill(KOFI_COLOR)
        .corner_radius(8)
        .min_size(Vec2::new(0.0, 32.0));
    if ui.add(kofi).on_hover_text(format!("Opens {KOFI_URL} in your browser")).clicked() {
        open_url(KOFI_URL);
    }
}

fn open_url(url: &str) {
    let lower = url.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")) {
        return;
    }
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn file_stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn short_path(p: &Path) -> String {
    let s = p.display().to_string();
    if s.chars().count() > 34 {
        let tail: String = s.chars().rev().take(32).collect::<Vec<_>>().into_iter().rev().collect();
        format!("…{tail}")
    } else {
        s
    }
}

fn report_rows(ui: &mut egui::Ui, r: &CleanReport, p: &Palette) {
    let mut any = false;
    for reason in [Reason::HeaderFooter, Reason::PageNumber, Reason::Repeated, Reason::TocLeader, Reason::Image, Reason::Custom] {
        let n = r.count(reason);
        if n > 0 {
            any = true;
            stat_row(ui, reason.label(), n, reason_color(reason), p);
        }
    }
    for (label, n) in [
        ("Lines joined", r.joined_lines),
        ("Words repaired", r.hyphens_fixed),
        ("Bullets tidied", r.bullets_fixed),
        ("Headings made", r.headings_made),
    ] {
        if n > 0 {
            any = true;
            stat_row(ui, label, n, p.muted, p);
        }
    }
    if !any {
        ui.label(RichText::new("Nothing to clean in this file.").size(12.0).color(p.muted));
    }
    for b in &r.bad_rules {
        ui.label(RichText::new(format!("⚠ Rule not understood: {b}")).size(11.5).color(p.warn));
    }
}

fn changes_view(ui: &mut egui::Ui, d: &Doc, p: &Palette, restore: &mut Option<String>, unrestore: &mut Option<String>) {
    ScrollArea::vertical().id_salt(("changes", d.id)).auto_shrink([false, false]).show(ui, |ui| {
        if d.report.removed.is_empty() && d.keep.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("✨").size(30.0));
                ui.label(RichText::new("Nothing was removed from this file.").color(p.muted));
            });
            return;
        }
        ui.label(
            RichText::new("These lines were taken out as noise. Press Keep to put one back (every copy of it in this file).")
                .size(12.0)
                .color(p.muted),
        );
        ui.add_space(6.0);
        for (i, r) in d.report.removed.iter().enumerate() {
            if i >= 500 {
                ui.label(RichText::new(format!("…and {} more", d.report.removed.len() - i)).color(p.muted));
                break;
            }
            Frame::new().fill(p.card).corner_radius(8).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    reason_tag(ui, r.reason);
                    if let Some(pg) = r.page {
                        ui.label(RichText::new(format!("p.{pg}")).size(11.5).color(p.muted));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if r.reason != Reason::Image && ui.add(egui::Button::new(RichText::new("Keep").size(12.0)).small()).clicked() {
                            *restore = Some(r.text.clone());
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(&r.text).monospace().color(p.text).strikethrough()).truncate());
                        });
                    });
                });
            });
        }
        if !d.keep.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("KEPT BY YOU").size(11.0).strong().color(p.muted));
            let mut kept: Vec<&String> = d.keep.iter().collect();
            kept.sort();
            for k in kept {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(k).monospace().color(p.text));
                    if ui.small_button("Remove again").clicked() {
                        *unrestore = Some(k.clone());
                    }
                });
            }
        }
    });
}

/// Built-in example of what MarkItDown returns for a small PDF report, so the
/// cleanup tool can be tried without any files.
const SAMPLE: &str = "Northwind Analytics | Internal\n\nQUARTERLY BUSINESS REVIEW\n\nSummary\n\nThe quarterly review covers progress across all teams. Revenue grew in every\nregion, with the strongest gains in the northern markets. Hiring kept pace with\ndemand and customer satisfaction scores improved for the third straight quar-\nter.\n\nContents\n\nHighlights ........................ 2\nRisks and next steps .............. 3\n\nPage 1 of 3\nConfidential - do not distribute\n\n\u{c}Northwind Analytics | Internal\n\nHIGHLIGHTS\n\n• Revenue up 14% compared with the same quarter last year\n• Two new regional offices opened on schedule\n• Support response time cut from 9 hours to 4 hours\n\nThe new reporting dashboard entered beta with twelve pilot customers. Early\nfeedback shows that teams check it daily and want more export options.\n\nPage 2 of 3\nConfidential - do not distribute\n\n\u{c}Northwind Analytics | Internal\n\nRISKS AND NEXT STEPS\n\nSupplier costs remain the largest risk. The team will review contracts and\nlook for a second supplier before the end of next quarter.\n\n▪ Finish the dashboard beta\n▪ Improve onboarding for new customers\n▪ Publish the annual plan\n\nPage 3 of 3\nConfidential - do not distribute\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_markdown_rules() {
        let dir = std::env::temp_dir().join("markdown-studio-test-folder");
        let _ = std::fs::create_dir_all(&dir);
        for f in ["report.pdf", "report.md", "report (2).md", "notes.md", "memo.clean.md"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        assert!(is_own_output(&dir.join("report.md")));
        assert!(is_own_output(&dir.join("report (2).md")));
        assert!(is_own_output(&dir.join("memo.clean.md")));
        assert!(!is_own_output(&dir.join("notes.md")));
        assert!(!is_own_output(&dir.join("report.pdf")));
        let mut found = Vec::new();
        collect_folder(&dir, &mut found, 0);
        let names: Vec<String> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["notes.md", "report.pdf"]);
    }
}
