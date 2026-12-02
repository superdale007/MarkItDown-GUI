#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cleanup;
mod converter;
mod sha256;
mod shortcut;
mod textview;
mod theme;
mod update;
mod web;
mod widgets;

use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn main() -> eframe::Result<()> {
    let mut shot_path: Option<PathBuf> = None;
    let mut sample = false;
    let mut light = false;
    let mut tab: Option<String> = None;
    let mut no_wait = false;
    let mut settings = false;
    let mut about = false;
    let mut frames: Option<u32> = None;
    let mut fake_update = false;
    let mut start_menu = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => shot_path = args.next().map(PathBuf::from),
            "--sample" => sample = true,
            "--light" => light = true,
            "--tab" => tab = args.next(),
            "--no-wait" => no_wait = true,
            "--settings" => settings = true,
            "--about" => about = true,
            "--fake-update" => fake_update = true,
            "--start-menu" => start_menu = true,
            "--frames" => frames = args.next().and_then(|f| f.parse().ok()),
            _ => {
                let p = PathBuf::from(&a);
                if p.exists() {
                    files.push(p);
                }
            }
        }
    }

    // Remove the previous program file left behind by an in-app update.
    update::clean_up_old();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Markdown Studio")
        .with_app_id("markdown-studio")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 600.0])
        .with_drag_and_drop(true)
        .with_icon(Arc::new(app_icon()));

    let screenshot = shot_path.is_some();
    if screenshot {
        // Never steal focus from what the person is doing; on Windows also stay behind.
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        persist_window: !screenshot,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if screenshot {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }

    let plan = shot_path.map(|path| app::ScreenshotPlan {
        path,
        frames: frames.unwrap_or(120),
        wait: if no_wait { 0 } else { 1800 },
        tab: tab.clone(),
        requested: false,
        done: Arc::new(AtomicBool::new(false)),
    });

    eframe::run_native(
        "Markdown Studio",
        options,
        Box::new(move |cc| {
            if plan.is_some() {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            }
            let mut app = app::App::new(cc, plan, sample, files);
            if about {
                app.open_about();
            }
            if settings {
                app.open_settings();
            }
            if light {
                app.set_dark(false);
            }
            if fake_update {
                app.fake_update();
            }
            if start_menu {
                app.offer_start_menu();
            }
            Ok(Box::new(app))
        }),
    )
}

/// Save an egui screenshot as a PNG file.
pub fn save_png(img: &egui::ColorImage, path: &Path) {
    let [w, h] = img.resolution();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for px in img.pixels() {
        let [r, g, b, _] = px.to_srgba_unmultiplied();
        bytes.extend_from_slice(&[r, g, b, 255]);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
        Some(buf) => {
            if let Err(e) = buf.save(path) {
                eprintln!("could not save screenshot: {e}");
            }
        }
        None => eprintln!("screenshot had an unexpected size"),
    }
}

/// The window icon: the same indigo "M↓" tile as the Start menu shortcut.
fn app_icon() -> egui::IconData {
    let n = 64u32;
    egui::IconData { rgba: shortcut::icon_rgba(n), width: n, height: n }
}
