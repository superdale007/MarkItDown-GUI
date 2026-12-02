//! Runs Microsoft MarkItDown on this computer to turn a document into Markdown.
//!
//! When MarkItDown's Python is found, a small bridge script (bridge.py) runs it
//! so the app gets page-by-page progress and can read scanned pages with a local
//! OCR engine. Otherwise the plain `markitdown` command is used. Plain-text files
//! also work without MarkItDown.
//!
//! Privacy: nothing is uploaded. MarkItDown never gets plugins, Document
//! Intelligence, Content Understanding or an LLM client, so no cloud service
//! (Microsoft or otherwise) is contacted.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

const BRIDGE: &str = include_str!("bridge.py");

#[derive(Clone, Debug)]
pub struct Backend {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub version: String,
    /// Python that can import markitdown (enables progress and OCR).
    pub python: Option<PathBuf>,
    /// Local OCR engine found ("RapidOCR" / "Tesseract").
    pub ocr: Option<String>,
}

impl Backend {
    pub fn describe(&self) -> String {
        let mut s = self.program.display().to_string();
        for a in &self.args {
            s.push(' ');
            s.push_str(a);
        }
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OcrMode {
    Off,
    Auto,
    Always,
}

#[derive(Clone, Debug)]
pub struct ConvertSettings {
    pub keep_data_uris: bool,
    pub ocr: OcrMode,
}

/// What the converter reports while it works.
pub enum Event {
    Progress { fraction: Option<f32>, message: String, page: Option<u32>, pages: Option<u32> },
    Notice(String),
}

pub struct Converted {
    pub text: String,
    pub notices: Vec<String>,
}

pub const CANCELLED: &str = "You cancelled this conversion.";

fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .env("PYTHONWARNINGS", "ignore")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Write the bridge script to a private temp folder (rewritten when it changes).
fn bridge_path() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("markdown-studio");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join("bridge.py");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(BRIDGE) {
        std::fs::write(&path, BRIDGE).ok()?;
    }
    Some(path)
}

fn try_backend(program: PathBuf, args: Vec<String>) -> Option<Backend> {
    let out = command(&program).args(&args).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !text.to_lowercase().contains("markitdown") {
        return None;
    }
    Some(Backend { program, args, version: text, python: None, ocr: None })
}

#[derive(Deserialize)]
struct Probe {
    markitdown: Option<String>,
    ocr: Option<String>,
}

/// Ask a Python whether it has markitdown (and an OCR engine).
fn probe_python(python: &Path) -> Option<Probe> {
    let bridge = bridge_path()?;
    let out = command(python).arg(bridge).arg("--probe").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().rev().find(|l| l.trim_start().starts_with('{'))?;
    let p: Probe = serde_json::from_str(line).ok()?;
    p.markitdown.as_ref()?;
    Some(p)
}

/// Full path of a program found on PATH.
fn which(name: &Path) -> Option<PathBuf> {
    if name.components().count() > 1 {
        return Some(name.to_path_buf());
    }
    let exts: &[&str] = if cfg!(windows) { &["exe", "cmd", "bat"] } else { &[""] };
    for dir in std::env::split_paths(&std::env::var_os("PATH")?) {
        for e in exts {
            let mut p = dir.join(name);
            if !e.is_empty() {
                p.set_extension(e);
            }
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn attach_python(mut b: Backend) -> Backend {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let program = which(&b.program).unwrap_or_else(|| b.program.clone());
    if b.args.first().map(String::as_str) == Some("-m") {
        candidates.push(b.program.clone());
    }
    // ...\PythonXY\Scripts\markitdown.exe -> ...\PythonXY\python.exe
    if let Some(scripts) = program.parent() {
        if scripts.file_name().is_some_and(|n| n.eq_ignore_ascii_case("scripts")) {
            if let Some(root) = scripts.parent() {
                candidates.push(root.join(if cfg!(windows) { "python.exe" } else { "python" }));
            }
        }
        // venv/bin/markitdown -> venv/bin/python
        candidates.push(scripts.join("python"));
    }
    candidates.extend(["python", "python3", "py"].map(PathBuf::from));
    for c in candidates {
        if c.components().count() > 1 && !c.exists() {
            continue;
        }
        if let Some(p) = probe_python(&c) {
            b.python = Some(c);
            b.ocr = p.ocr;
            break;
        }
    }
    b
}

/// Look for MarkItDown: a command the person typed in Settings first, then the
/// `markitdown` command, then common Python folders, then Python's `-m markitdown`.
pub fn detect(custom: &str) -> Option<Backend> {
    find_cli(custom).map(attach_python)
}

fn find_cli(custom: &str) -> Option<Backend> {
    let custom = custom.trim();
    if !custom.is_empty() {
        let mut parts = split_command(custom);
        if !parts.is_empty() {
            let program = PathBuf::from(parts.remove(0));
            if let Some(b) = try_backend(program, parts) {
                return Some(b);
            }
        }
    }
    if let Some(b) = try_backend("markitdown".into(), vec![]) {
        return Some(b);
    }
    // Common install folders that may not be on PATH (Windows Python installs).
    #[cfg(windows)]
    {
        let mut roots: Vec<PathBuf> = vec![PathBuf::from("C:\\")];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            roots.push(PathBuf::from(local).join("Programs").join("Python"));
        }
        if let Ok(app) = std::env::var("APPDATA") {
            roots.push(PathBuf::from(app).join("Python"));
        }
        for root in roots {
            let Ok(entries) = std::fs::read_dir(&root) else { continue };
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.to_lowercase().starts_with("python"))
                })
                .collect();
            dirs.sort();
            dirs.reverse();
            for d in dirs {
                let exe = d.join("Scripts").join("markitdown.exe");
                if exe.exists() {
                    if let Some(b) = try_backend(exe, vec![]) {
                        return Some(b);
                    }
                }
            }
        }
    }
    for py in ["python", "python3", "py"] {
        if let Some(b) = try_backend(py.into(), vec!["-m".into(), "markitdown".into()]) {
            return Some(b);
        }
    }
    None
}

/// Install the free RapidOCR reader into MarkItDown's Python (runs only when the
/// person presses the button in Settings).
pub fn install_ocr(python: &Path) -> Result<(), String> {
    let out = command(python)
        .args(["-m", "pip", "install", "--disable-pip-version-check", "rapidocr", "onnxruntime"])
        .output()
        .map_err(|e| format!("Couldn't start the installer: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Install failed.");
        Err(last.trim().to_string())
    }
}

fn split_command(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub const PLAIN_TEXT: &[&str] = &["txt", "text", "md", "markdown", "log", "rst"];

pub fn is_plain_text(path: &Path) -> bool {
    ext(path).is_some_and(|e| PLAIN_TEXT.contains(&e.as_str()))
}

pub fn ext(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase())
}

/// File types the app accepts (used to filter folders and the file picker).
pub const SUPPORTED: &[&str] = &[
    "pdf", "docx", "doc", "pptx", "ppt", "xlsx", "xls", "csv", "html", "htm", "xml", "json",
    "epub", "txt", "text", "md", "markdown", "log", "rst", "rtf", "odt", "msg", "ipynb", "zip",
    "png", "jpg", "jpeg", "tif", "tiff", "bmp", "webp",
];

pub fn is_supported(path: &Path) -> bool {
    ext(path).is_some_and(|e| SUPPORTED.contains(&e.as_str()))
}

/// Convert one file. Runs on a worker thread; `on_event` reports progress.
pub fn convert(
    backend: Option<&Backend>,
    path: &Path,
    s: &ConvertSettings,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(Event),
) -> Result<Converted, String> {
    let Some(b) = backend else {
        if is_plain_text(path) {
            return read_plain(path).map(|text| Converted { text, notices: vec![] });
        }
        return Err("MarkItDown isn't installed, so only plain-text files can be converted. \
                    Open Settings to see how to install it."
            .into());
    };
    let mut cmd;
    match (&b.python, bridge_path()) {
        (Some(py), Some(bridge)) => {
            cmd = command(py);
            cmd.arg(bridge).arg(path).arg("--ocr").arg(match s.ocr {
                OcrMode::Off => "off",
                OcrMode::Auto => "auto",
                OcrMode::Always => "always",
            });
        }
        _ => {
            cmd = command(&b.program);
            cmd.args(&b.args).arg(path);
            on_event(Event::Progress {
                fraction: None,
                message: "Converting with MarkItDown".into(),
                page: None,
                pages: None,
            });
        }
    }
    if s.keep_data_uris {
        cmd.arg("--keep-data-uris");
    }
    let (status, stdout, stderr, notices) = run_streaming(cmd, cancel, on_event)?;
    if status {
        Ok(Converted { text: stdout, notices })
    } else if is_plain_text(path) {
        read_plain(path).map(|text| Converted { text, notices: vec![] })
    } else {
        Err(friendly_error(&stderr))
    }
}

/// Run a process, reading progress lines from stderr while it works.
fn run_streaming(
    mut cmd: Command,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(Event),
) -> Result<(bool, String, String, Vec<String>), String> {
    let mut child = cmd.spawn().map_err(|e| format!("Could not start MarkItDown: {e}"))?;
    let mut out = child.stdout.take().expect("stdout");
    let err = child.stderr.take().expect("stderr");
    let out_thread = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = out.read_to_end(&mut v);
        v
    });
    let (tx, rx) = channel::<Result<serde_json::Value, String>>();
    let err_thread = std::thread::spawn(move || {
        let mut reader = BufReader::new(err);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&buf).trim_end().to_string();
                    let msg = match line.strip_prefix("@@").map(serde_json::from_str) {
                        Some(Ok(v)) => Ok(v),
                        _ => Err(line),
                    };
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut stderr_text = String::new();
    let mut notices = Vec::new();
    let mut handle = |m: Result<serde_json::Value, String>, on_event: &mut dyn FnMut(Event)| match m {
        Ok(v) => {
            if let Some(n) = v.get("notice").and_then(|n| n.as_str()) {
                notices.push(n.to_string());
                on_event(Event::Notice(n.to_string()));
            } else {
                let num = |k: &str| v.get(k).and_then(|x| x.as_f64());
                on_event(Event::Progress {
                    fraction: num("f").map(|f| f.clamp(0.0, 1.0) as f32),
                    message: v.get("msg").and_then(|m| m.as_str()).unwrap_or("").to_string(),
                    page: num("page").map(|p| p as u32),
                    pages: num("pages").map(|p| p as u32),
                });
            }
        }
        Err(line) => {
            stderr_text.push_str(&line);
            stderr_text.push('\n');
        }
    };

    let status = loop {
        while let Ok(m) = rx.try_recv() {
            handle(m, on_event);
        }
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_thread.join();
            let _ = err_thread.join();
            return Err(CANCELLED.into());
        }
        match child.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(format!("MarkItDown stopped unexpectedly: {e}")),
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let _ = err_thread.join();
    while let Ok(m) = rx.try_recv() {
        handle(m, on_event);
    }
    Ok((status, String::from_utf8_lossy(&stdout).into_owned(), stderr_text, notices))
}

fn read_plain(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read the file: {e}"))?;
    let text = match String::from_utf8(bytes.clone()) {
        Ok(t) => t,
        Err(_) => {
            // UTF-16 with a byte-order mark (common for Windows text files).
            if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
                let u: Vec<u16> =
                    bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                String::from_utf16_lossy(&u)
            } else {
                bytes.iter().map(|&b| b as char).collect() // Latin-1 fallback
            }
        }
    };
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

fn friendly_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.contains("RuntimeWarning") && !l.starts_with("warn("))
        .collect();
    let last = lines.last().copied().unwrap_or("MarkItDown could not convert this file.");
    if last.contains("UnsupportedFormatException") || last.contains("not supported") {
        return "MarkItDown doesn't support this kind of file.".into();
    }
    if last.contains("MissingDependencyException") || last.contains("pip install") {
        return format!(
            "MarkItDown needs an extra part for this file type. Try installing \"markitdown[all]\". ({last})"
        );
    }
    let mut s = last.to_string();
    if s.len() > 300 {
        s.truncate(300);
        s.push('…');
    }
    s
}
