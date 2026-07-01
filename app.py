"""
MarkItDown GUI -- Entry Point
Cross-platform desktop GUI for Microsoft MarkItDown (by the AutoGen Team).

Usage:
    python app.py

GitHub: https://github.com/microsoft/markitdown
"""

import sys
import os

# ---------------------------------------------------------------------------
# PATH RESOLUTION -- must happen before ANY other imports
# ---------------------------------------------------------------------------

def _resolve_app_dir():
    """Return the absolute path to the directory containing app.py."""
    try:
        candidate = os.path.dirname(os.path.realpath(__file__))
        if os.path.isfile(os.path.join(candidate, "app.py")):
            return candidate
    except Exception:
        pass
    try:
        candidate = os.path.dirname(os.path.realpath(os.path.abspath(sys.argv[0])))
        if os.path.isfile(os.path.join(candidate, "app.py")):
            return candidate
    except Exception:
        pass
    return os.getcwd()


APP_DIR = _resolve_app_dir()
os.chdir(APP_DIR)
if APP_DIR not in sys.path:
    sys.path.insert(0, APP_DIR)


def check_gui_deps():
    missing = []
    try:
        import customtkinter
    except ImportError:
        missing.append("customtkinter")
    try:
        import tkinter
    except ImportError:
        missing.append("tkinter  (reinstall Python and check 'tcl/tk' option)")
    if missing:
        print("ERROR: Missing required GUI packages:")
        for m in missing:
            print(f"  - {m}")
        print("\nRun:  pip install customtkinter tkinterdnd2")
        sys.exit(1)


def main():
    check_gui_deps()

    import customtkinter as ctk
    from src.config_manager import load_config, is_markitdown_installed
    from src.ui.main_window import MainWindow

    config = load_config()

    ctk.set_appearance_mode(config.get("theme", "dark"))
    ctk.set_default_color_theme("blue")

    # MainWindow is a ctk.CTk root with TkinterDnD.require() called inside it.
    # This is the officially documented approach for CustomTkinter + tkinterdnd2.
    app = MainWindow(config)

    first_run = config.get("first_run", True)
    markitdown_missing = not is_markitdown_installed()

    if first_run or markitdown_missing:
        from src.ui.setup_wizard import SetupWizard

        def on_wizard_complete(cfg):
            app.refresh_config(cfg)
            app.deiconify()
            app.lift()
            app.focus_force()

        app.withdraw()
        SetupWizard(app, config, on_wizard_complete)
    else:
        app.deiconify()

    app.mainloop()


if __name__ == "__main__":
    main()
