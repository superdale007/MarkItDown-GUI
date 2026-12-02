//! Windows (GNU toolchain without MinGW) link helper.
//!
//! The patched `windows-link` crate (see vendor/) links each Windows DLL by file
//! name, and GNU ld reads the DLLs straight from System32. Some names that the
//! Windows API crates declare are "API sets" with no file on disk; this app
//! doesn't call anything from them, so an empty library stands in for each.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Published builds get the GitHub repository name for in-app updates (release.yml).
    println!("cargo:rerun-if-env-changed=MDS_UPDATE_REPO");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.ends_with("windows-gnu") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("winlibs");
    std::fs::create_dir_all(&out).expect("create winlibs");
    let sys = std::path::PathBuf::from(
        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()),
    )
    .join("System32");
    for name in API_SETS {
        let real = [sys.join(name), sys.join("downlevel").join(name)]
            .into_iter()
            .find(|p| p.exists());
        let dest = out.join(name);
        match real {
            // Windows has the real DLL (e.g. in System32\downlevel): use a copy of it.
            // Otherwise an empty archive stands in.
            Some(p) => {
                let _ = std::fs::remove_file(&dest);
                let _ = std::fs::copy(p, &dest);
            }
            None => std::fs::write(&dest, b"!<arch>\n").expect("write stub"),
        }
    }
    println!("cargo:rustc-link-search=native={}", out.display());
}

const API_SETS: &[&str] = &[
    "api-ms-win-core-errorhandling-l1-1-3.dll",
    "api-ms-win-core-file-fromapp-l1-1-0.dll",
    "api-ms-win-core-handle-l1-1-0.dll",
    "api-ms-win-core-ioring-l1-1-0.dll",
    "api-ms-win-core-libraryloader-l2-1-0.dll",
    "api-ms-win-core-marshal-l1-1-0.dll",
    "api-ms-win-core-memory-l1-1-3.dll",
    "api-ms-win-core-memory-l1-1-4.dll",
    "api-ms-win-core-memory-l1-1-5.dll",
    "api-ms-win-core-memory-l1-1-6.dll",
    "api-ms-win-core-memory-l1-1-7.dll",
    "api-ms-win-core-memory-l1-1-8.dll",
    "api-ms-win-core-path-l1-1-0.dll",
    "api-ms-win-core-psm-appnotify-l1-1-0.dll",
    "api-ms-win-core-psm-appnotify-l1-1-1.dll",
    "api-ms-win-core-synch-l1-2-0.dll",
    "api-ms-win-core-util-l1-1-1.dll",
    "api-ms-win-core-winrt-error-l1-1-0.dll",
    "api-ms-win-core-winrt-l1-1-0.dll",
    "api-ms-win-core-wow64-l1-1-1.dll",
    "api-ms-win-security-base-l1-2-2.dll",
    "api-ms-win-shcore-scaling-l1-1-0.dll",
    "api-ms-win-shcore-scaling-l1-1-1.dll",
    "api-ms-win-shcore-scaling-l1-1-2.dll",
    "dxcompiler.dll",
    "mrmsupport.dll",
];
