//! A menu entry so Markdown Studio can be found like any installed program:
//! the Windows Start menu (and so Windows search), the Mac Applications folder
//! (Launchpad and Spotlight), or the Linux app menu. Everything goes in the
//! person's own folders, so no administrator rights are needed and in-app
//! updates keep working. (Same approach as HomeNet Watch.)

use std::path::PathBuf;

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

/// Folder for the app's own files (the shortcut icon).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Markdown Studio")
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support/Markdown Studio"))
            .unwrap_or_else(std::env::temp_dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(std::env::temp_dir)
            .join("markdown-studio")
    }
}

/// What the menu is called on this system.
pub fn menu_name() -> &'static str {
    if cfg!(windows) {
        "Start menu"
    } else if cfg!(target_os = "macos") {
        "Applications folder"
    } else {
        "app menu"
    }
}

/// Where the entry lives.
pub fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|a| PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\Markdown Studio.lnk"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications/Markdown Studio.app"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(base.join("applications/markdown-studio.desktop"))
    }
}

pub fn exists() -> bool {
    path().map(|p| p.exists()).unwrap_or(false)
}

/// The app's icon as a square picture of `n` pixels: an indigo tile with a
/// white "M" and down arrow (the same mark as the logo in the window).
pub fn icon_rgba(n: u32) -> Vec<u8> {
    let s = n as f32 / 32.0;
    let mut px = vec![0u8; (n * n * 4) as usize];
    let tile = [99u8, 102, 241];
    let white = [255u8, 255, 255];
    // Logo strokes in a 32-unit square (scaled from the 30-unit window logo).
    let k = 32.0 / 30.0;
    let p = |x: f32, y: f32| (16.0 + x * k, 16.0 + y * k);
    let strokes: [[(f32, f32); 2]; 7] = [
        [p(-9.5, 6.0), p(-9.5, -6.0)],
        [p(-9.5, -6.0), p(-5.5, 1.0)],
        [p(-5.5, 1.0), p(-1.5, -6.0)],
        [p(-1.5, -6.0), p(-1.5, 6.0)],
        [p(6.5, -6.0), p(6.5, 6.0)],
        [p(3.0, 2.5), p(6.5, 6.0)],
        [p(10.0, 2.5), p(6.5, 6.0)],
    ];
    let half = 1.3 * k;
    let seg_dist = |q: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((q.0 - a.0 - t * dx).powi(2) + (q.1 - a.1 - t * dy).powi(2)).sqrt()
    };
    for y in 0..n {
        for x in 0..n {
            let (mut cover, mut line) = (0.0f32, 0.0f32);
            for sy in 0..3 {
                for sx in 0..3 {
                    let fx = (x as f32 + (sx as f32 + 0.5) / 3.0) / s;
                    let fy = (y as f32 + (sy as f32 + 0.5) / 3.0) / s;
                    let r = 8.0;
                    let (cx, cy) = (fx.clamp(r, 32.0 - r), fy.clamp(r, 32.0 - r));
                    if (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                        cover += 1.0 / 9.0;
                        let d = strokes.iter().map(|st| seg_dist((fx, fy), st[0], st[1])).fold(f32::MAX, f32::min);
                        if d <= half {
                            line += 1.0 / 9.0;
                        }
                    }
                }
            }
            if cover > 0.0 {
                let i = ((y * n + x) * 4) as usize;
                let t = line / cover;
                for c in 0..3 {
                    px[i + c] = (tile[c] as f32 * (1.0 - t) + white[c] as f32 * t).round() as u8;
                }
                px[i + 3] = (cover * 255.0).round() as u8;
            }
        }
    }
    px
}

/// The icon as a PNG file.
pub fn icon_png(n: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_raw(n, n, icon_rgba(n)).expect("icon size");
    let mut out = std::io::Cursor::new(Vec::new());
    let _ = img.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

/// A Windows .ico holding one 256-pixel PNG picture.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn icon_ico() -> Vec<u8> {
    let png = icon_png(256);
    let mut v = vec![0, 0, 1, 0, 1, 0]; // icon file, one picture
    v.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0]); // 256x256, 32-bit colour
    v.extend_from_slice(&(png.len() as u32).to_le_bytes());
    v.extend_from_slice(&22u32.to_le_bytes());
    v.extend_from_slice(&png);
    v
}

/// A Mac .icns holding 256 and 512-pixel PNG pictures.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn icon_icns() -> Vec<u8> {
    let mut body = vec![];
    for (kind, n) in [(b"ic08", 256u32), (b"ic09", 512u32)] {
        let png = icon_png(n);
        body.extend_from_slice(kind);
        body.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut v = b"icns".to_vec();
    v.extend_from_slice(&((body.len() + 8) as u32).to_be_bytes());
    v.extend_from_slice(&body);
    v
}

/// Create (or refresh) the menu entry for this copy of the program. Returns where it went.
pub fn add() -> Result<String, String> {
    let p = path().ok_or("Couldn't find your menu folder")?;
    let me = exe();
    if me.is_empty() {
        return Err("Couldn't tell where this program is".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let ico = data_dir().join("markdown-studio.ico");
        let _ = std::fs::create_dir_all(data_dir());
        std::fs::write(&ico, icon_ico()).map_err(|e| e.to_string())?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let dir = std::path::Path::new(&me).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        // Windows' built-in shortcut maker, through PowerShell (paths passed safely via environment).
        let script = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:MDS_LNK); \
            $s.TargetPath = $env:MDS_EXE; $s.WorkingDirectory = $env:MDS_DIR; $s.IconLocation = $env:MDS_ICO + ',0'; \
            $s.Description = 'Documents to clean Markdown, by DDID'; $s.Save()";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("MDS_LNK", &p)
            .env("MDS_EXE", &me)
            .env("MDS_DIR", &dir)
            .env("MDS_ICO", &ico)
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("Couldn't run Windows' shortcut maker: {e}"))?;
        if !p.exists() {
            let err = String::from_utf8_lossy(&out.stderr)
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("unknown reason")
                .trim()
                .to_string();
            return Err(format!("Windows didn't create the shortcut ({err})"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        let contents = p.join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(contents.join("Resources")).map_err(|e| e.to_string())?;
        let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>CFBundleName</key><string>Markdown Studio</string>\n<key>CFBundleDisplayName</key><string>Markdown Studio</string>\n<key>CFBundleIdentifier</key><string>com.daledumbsitdown.markdownstudio.launcher</string>\n<key>CFBundleExecutable</key><string>launch</string>\n<key>CFBundleIconFile</key><string>icon</string>\n<key>CFBundlePackageType</key><string>APPL</string>\n<key>LSUIElement</key><false/>\n</dict></plist>\n";
        std::fs::write(contents.join("Info.plist"), plist).map_err(|e| e.to_string())?;
        let launcher = contents.join("MacOS/launch");
        let quoted = me.replace('\'', "'\\''");
        std::fs::write(&launcher, format!("#!/bin/sh\nexec '{quoted}' \"$@\"\n")).map_err(|e| e.to_string())?;
        std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        std::fs::write(contents.join("Resources/icon.icns"), icon_icns()).map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let icon = data_dir().join("markdown-studio.png");
        let _ = std::fs::create_dir_all(data_dir());
        std::fs::write(&icon, icon_png(256)).map_err(|e| e.to_string())?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Markdown Studio\nComment=Documents to clean Markdown, by DDID\nExec=\"{}\" %F\nIcon={}\nCategories=Office;Utility;TextTools;\nMimeType=application/pdf;application/vnd.openxmlformats-officedocument.wordprocessingml.document;text/plain;text/markdown;\nTerminal=false\n",
            me,
            icon.display()
        );
        std::fs::write(&p, entry).map_err(|e| e.to_string())?;
    }
    Ok(p.display().to_string())
}

/// Take the menu entry away (the program itself stays where it is).
pub fn remove() -> Result<(), String> {
    let Some(p) = path() else { return Ok(()) };
    if !p.exists() {
        return Ok(());
    }
    let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    r.map_err(|e| e.to_string())
}

/// "Added. Type …" message after adding.
pub fn added_message() -> String {
    match menu_name() {
        "Start menu" => "Added. Type \"Markdown\" in Windows search, or find it in the Start menu's app list \
                         (it can take a few seconds to appear)."
            .to_string(),
        "Applications folder" => "Added to your Applications folder. Find it in Launchpad or with Spotlight.".to_string(),
        _ => "Added to your app menu.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_files_are_well_formed() {
        let png = icon_png(64);
        assert_eq!(&png[1..4], b"PNG");
        let ico = icon_ico();
        assert_eq!(&ico[0..4], &[0, 0, 1, 0]);
        assert_eq!(&ico[22..26], &[0x89, b'P', b'N', b'G']);
        let icns = icon_icns();
        assert_eq!(&icns[0..4], b"icns");
        assert_eq!(u32::from_be_bytes([icns[4], icns[5], icns[6], icns[7]]) as usize, icns.len());
        let px = icon_rgba(64);
        assert_eq!(px[3], 0); // corner is see-through
        let mid = ((6 * 64 + 32) * 4) as usize;
        assert_eq!(px[mid + 3], 255); // tile is solid
    }

    // Makes a real shortcut in a scratch folder: APPDATA=<scratch> cargo test shortcut -- --ignored
    #[test]
    #[ignore]
    fn makes_and_removes_the_entry() {
        let p = path().unwrap();
        println!("entry: {}", p.display());
        add().unwrap();
        assert!(p.exists());
        remove().unwrap();
        assert!(!p.exists());
    }
}
