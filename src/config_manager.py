"""
MarkItDown GUI — Configuration Manager
Handles reading/writing settings.json and detecting install state.
"""

import json
import os
import sys
import subprocess
import shutil
from pathlib import Path

CONFIG_DIR = Path.home() / ".markitdown-gui"
CONFIG_FILE = CONFIG_DIR / "settings.json"

DEFAULT_CONFIG = {
    "version": "1.0.0",
    "theme": "dark",
    "install_method": None,          # "source" or "pypi"
    "markitdown_path": None,         # path to cloned repo (source install)
    "venv_path": None,               # path to virtual environment
    "output_dir": str(Path.home() / "Documents" / "MarkItDown Output"),
    "filename_template": "{name}_converted",
    "enable_plugins": False,
    "llm": {
        "provider": "None",
        "api_key": "",
        "base_url": "",
        "model": "",
    },
    "azure": {
        "docintel_endpoint": "",
        "cu_endpoint": "",
        "cu_analyzer_id": "",
    },
    "optional_deps_installed": [],
    "first_run": True,
}


def load_config() -> dict:
    """Load config from disk, merging with defaults for any missing keys."""
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    if not CONFIG_FILE.exists():
        save_config(DEFAULT_CONFIG)
        return DEFAULT_CONFIG.copy()
    try:
        with open(CONFIG_FILE, "r", encoding="utf-8") as f:
            data = json.load(f)
        # Deep merge with defaults to handle new keys in updates
        merged = _deep_merge(DEFAULT_CONFIG, data)
        return merged
    except (json.JSONDecodeError, IOError):
        return DEFAULT_CONFIG.copy()


def save_config(config: dict) -> None:
    """Save config to disk."""
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    with open(CONFIG_FILE, "w", encoding="utf-8") as f:
        json.dump(config, f, indent=2)


def _deep_merge(base: dict, override: dict) -> dict:
    """Recursively merge override into base, returning new dict."""
    result = base.copy()
    for key, value in override.items():
        if key in result and isinstance(result[key], dict) and isinstance(value, dict):
            result[key] = _deep_merge(result[key], value)
        else:
            result[key] = value
    return result


def is_markitdown_installed() -> bool:
    """Check if markitdown is importable in the current Python environment."""
    try:
        result = subprocess.run(
            [sys.executable, "-c", "import markitdown; print(markitdown.__version__)"],
            capture_output=True, text=True, timeout=10
        )
        return result.returncode == 0
    except Exception:
        return False


def get_markitdown_version() -> str:
    """Return the installed markitdown version string, or 'Not installed'."""
    try:
        result = subprocess.run(
            [sys.executable, "-c", "import markitdown; print(markitdown.__version__)"],
            capture_output=True, text=True, timeout=10
        )
        if result.returncode == 0:
            return result.stdout.strip()
    except Exception:
        pass
    return "Not installed"


def is_git_available() -> bool:
    """Check if git is available on PATH."""
    return shutil.which("git") is not None


def get_python_version() -> tuple:
    """Return (major, minor) of current Python."""
    return sys.version_info.major, sys.version_info.minor


def get_installed_plugins() -> list:
    """
    Return list of installed markitdown plugin packages.
    Detects packages registered under 'markitdown.plugin' OR 'markitdown.converters'
    entry point groups (markitdown-ocr uses 'markitdown.plugin').
    """
    plugins = []
    try:
        result = subprocess.run(
            [sys.executable, "-c",
             "import importlib.metadata as m; "
             "pkgs = set(); "
             "[pkgs.update(ep.dist.name for ep in m.entry_points(group=g)) "
             "for g in ('markitdown.plugin', 'markitdown.converters')]; "
             "print('\\n'.join(sorted(pkgs)))"],
            capture_output=True, text=True, timeout=15
        )
        if result.returncode == 0 and result.stdout.strip():
            plugins = [p.strip() for p in result.stdout.strip().split("\n") if p.strip()]
    except Exception:
        pass
    return plugins


def install_package(package_name: str, callback=None) -> tuple:
    """
    Install a pip package. Returns (success: bool, output: str).
    Optionally calls callback(line) for each line of output.
    """
    try:
        process = subprocess.Popen(
            [sys.executable, "-m", "pip", "install", package_name],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, bufsize=1
        )
        output_lines = []
        for line in process.stdout:
            line = line.rstrip()
            output_lines.append(line)
            if callback:
                callback(line)
        process.wait()
        return process.returncode == 0, "\n".join(output_lines)
    except Exception as e:
        return False, str(e)


# Named optional extras from markitdown's pyproject.toml (excluding [all] which
# bundles youtube-transcript-api~=1.0.0 — incompatible with Python 3.14+)
MARKITDOWN_EXTRAS = [
    ("pptx",                    "PowerPoint (.pptx) support"),
    ("docx",                    "Word (.docx) support"),
    ("xlsx",                    "Excel (.xlsx) support"),
    ("xls",                     "Excel legacy (.xls) support"),
    ("pdf",                     "PDF support"),
    ("outlook",                 "Outlook (.msg) support"),
    ("audio-transcription",     "Audio transcription support"),
    ("youtube-transcription",   "YouTube URL support"),
    ("az-doc-intel",            "Azure Document Intelligence support"),
    ("az-content-understanding","Azure Content Understanding support"),
]


def install_markitdown_with_extras(base_pkg: str, callback=None) -> tuple:
    """
    Install markitdown core, then each optional extra individually.
    Skips any extra that fails (e.g. youtube-transcript-api on Python 3.14+).
    Returns (success: bool, skipped: list[str]).
    """
    skipped = []

    # Step 1: Install core (no extras) — this always works
    if callback:
        callback(f"Installing MarkItDown core: pip install {base_pkg}")
        callback("-" * 50)

    try:
        process = subprocess.Popen(
            [sys.executable, "-m", "pip", "install", base_pkg],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, bufsize=1
        )
        for line in process.stdout:
            if callback:
                callback(line.rstrip())
        process.wait()
        if process.returncode != 0:
            return False, skipped
    except Exception as e:
        if callback:
            callback(f"Error: {e}")
        return False, skipped

    if callback:
        callback("")
        callback("Core installed. Now installing optional format extras...")
        callback("-" * 50)

    # Step 2: Install each extra individually
    for extra_key, extra_label in MARKITDOWN_EXTRAS:
        if callback:
            callback(f"Installing [{extra_key}] ({extra_label})...")

        # Determine the package spec
        if base_pkg.startswith("/") or base_pkg.startswith("file://"):
            # Editable source install: base_pkg is a path
            pkg_spec = f"{base_pkg}[{extra_key}]"
            install_args = [sys.executable, "-m", "pip", "install", "-e", pkg_spec]
        else:
            pkg_spec = f"markitdown[{extra_key}]"
            install_args = [sys.executable, "-m", "pip", "install", pkg_spec]

        try:
            result = subprocess.run(
                install_args,
                capture_output=True, text=True, timeout=120
            )
            if result.returncode == 0:
                if callback:
                    callback(f"  OK: [{extra_key}]")
            else:
                skipped.append(extra_key)
                if callback:
                    # Show only the key error line, not the full pip wall of text
                    err_lines = [l for l in result.stdout.splitlines()
                                 if l.startswith("ERROR:")]
                    short_err = err_lines[-1] if err_lines else "incompatible with this Python version"
                    callback(f"  SKIPPED [{extra_key}]: {short_err}")
        except subprocess.TimeoutExpired:
            skipped.append(extra_key)
            if callback:
                callback(f"  SKIPPED [{extra_key}]: timed out")
        except Exception as e:
            skipped.append(extra_key)
            if callback:
                callback(f"  SKIPPED [{extra_key}]: {e}")

    if callback:
        callback("")
        callback("-" * 50)
        if skipped:
            callback(f"Skipped {len(skipped)} extras (incompatible with your Python version):")
            for s in skipped:
                callback(f"  - [{s}]")
            callback("These can be installed manually later when compatible packages are released.")
        else:
            callback("All optional extras installed successfully.")

    return True, skipped


# Official MarkItDown repo URL (defined here to avoid circular src imports)
_MARKITDOWN_REPO_URL = "https://github.com/microsoft/markitdown.git"


def clone_and_install_markitdown(target_dir: str, callback=None) -> tuple:
    """
    Clone markitdown from GitHub and install from source.
    Follows the official AutoGen Team instructions.
    Uses per-extra installation to handle Python 3.14+ compatibility.
    Returns (success: bool, message: str).
    """
    target_path = Path(target_dir) / "markitdown"

    # Step 1: Clone
    if callback:
        callback("Cloning from https://github.com/microsoft/markitdown.git ...")
    try:
        clone_result = subprocess.run(
            ["git", "clone", _MARKITDOWN_REPO_URL, str(target_path)],
            capture_output=True, text=True, timeout=120
        )
        if clone_result.returncode != 0:
            err = clone_result.stderr.strip()
            if target_path.exists():
                if callback:
                    callback("Directory exists — attempting git pull instead...")
                pull_result = subprocess.run(
                    ["git", "-C", str(target_path), "pull"],
                    capture_output=True, text=True, timeout=60
                )
                if pull_result.returncode != 0:
                    return False, f"git pull failed: {pull_result.stderr.strip()}"
            else:
                return False, f"git clone failed: {err}"
    except subprocess.TimeoutExpired:
        return False, "git clone timed out. Check your internet connection."
    except FileNotFoundError:
        return False, "git is not installed. Please install git and try again."

    # Step 2: Install core + extras individually
    base_path = str(target_path / "packages" / "markitdown")
    if callback:
        callback(f"Installing from source: {base_path}")

    success, skipped = install_markitdown_with_extras(base_path, callback=callback)

    if success:
        if callback:
            callback("MarkItDown installed successfully from source!")
        return True, str(target_path)
    else:
        return False, "Core installation failed. See log above."


def install_markitdown_pypi(callback=None) -> tuple:
    """
    Install markitdown from PyPI using per-extra strategy.
    Returns (success: bool, skipped: list[str]).
    """
    return install_markitdown_with_extras("markitdown", callback=callback)
