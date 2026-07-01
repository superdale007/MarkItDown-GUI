"""
MarkItDown GUI — First-Run Setup Wizard
Guides the user through installing MarkItDown per the official AutoGen Team instructions.
"""

import customtkinter as ctk
import threading
import sys
import os
from pathlib import Path


class SetupWizard(ctk.CTkToplevel):
    """
    Modal setup wizard that runs on first launch or when MarkItDown is not detected.
    Follows the official installation instructions from https://github.com/microsoft/markitdown
    """

    def __init__(self, parent, config: dict, on_complete_callback):
        super().__init__(parent)
        self.config = config
        self.on_complete = on_complete_callback
        self.install_success = False

        self.title("MarkItDown GUI — Setup")
        self.geometry("680x560")
        self.resizable(False, False)
        self.grab_set()  # Modal
        self.focus_force()

        # Center on screen
        self.update_idletasks()
        x = (self.winfo_screenwidth() // 2) - 340
        y = (self.winfo_screenheight() // 2) - 280
        self.geometry(f"+{x}+{y}")

        self.current_step = 0
        self.steps = [
            self._build_welcome_step,
            self._build_python_check_step,
            self._build_install_method_step,
            self._build_install_step,
            self._build_complete_step,
        ]

        self._main_frame = ctk.CTkFrame(self, fg_color="transparent")
        self._main_frame.pack(fill="both", expand=True, padx=30, pady=20)

        self._render_step()

    # ─── Step Rendering ────────────────────────────────────────────────────────

    def _clear_frame(self):
        for widget in self._main_frame.winfo_children():
            widget.destroy()

    def _render_step(self):
        self._clear_frame()
        self.steps[self.current_step]()

    def _next_step(self):
        self.current_step += 1
        if self.current_step < len(self.steps):
            self._render_step()

    def _prev_step(self):
        if self.current_step > 0:
            self.current_step -= 1
            self._render_step()

    # ─── Navigation Bar ────────────────────────────────────────────────────────

    def _add_nav_buttons(self, back=True, next_text="Next →", next_cmd=None, next_enabled=True):
        nav = ctk.CTkFrame(self._main_frame, fg_color="transparent")
        nav.pack(side="bottom", fill="x", pady=(10, 0))

        step_label = ctk.CTkLabel(
            nav,
            text=f"Step {self.current_step + 1} of {len(self.steps)}",
            text_color="gray"
        )
        step_label.pack(side="left")

        if back and self.current_step > 0:
            ctk.CTkButton(nav, text="← Back", width=100,
                          fg_color="gray40", hover_color="gray30",
                          command=self._prev_step).pack(side="left", padx=(10, 0))

        if next_cmd:
            ctk.CTkButton(
                nav, text=next_text, width=140,
                state="normal" if next_enabled else "disabled",
                command=next_cmd
            ).pack(side="right")

    # ─── Step 1: Welcome ───────────────────────────────────────────────────────

    def _build_welcome_step(self):
        ctk.CTkLabel(
            self._main_frame,
            text="Welcome to MarkItDown GUI",
            font=ctk.CTkFont(size=24, weight="bold")
        ).pack(pady=(10, 5))

        ctk.CTkLabel(
            self._main_frame,
            text="Built on Microsoft's MarkItDown — by the AutoGen Team",
            font=ctk.CTkFont(size=13),
            text_color="gray"
        ).pack(pady=(0, 20))

        info_box = ctk.CTkTextbox(self._main_frame, height=220, wrap="word",
                                  font=ctk.CTkFont(size=13))
        info_box.pack(fill="x", pady=(0, 10))
        info_box.insert("end",
            "This setup wizard will:\n\n"
            "  1.  Check your Python version (3.10+ required)\n"
            "  2.  Install MarkItDown from the official GitHub source\n"
            "       → github.com/microsoft/markitdown\n"
            "  3.  Install all optional format dependencies\n"
            "  4.  Set up the GUI and you're ready to go!\n\n"
            "MarkItDown converts PDFs, Word docs, PowerPoints, Excel sheets,\n"
            "images, audio, HTML, YouTube URLs, and more — all to clean Markdown\n"
            "that's ready for LLMs, RAG pipelines, or just plain reading.\n\n"
            "This only runs once. You can re-run it anytime from Settings."
        )
        info_box.configure(state="disabled")

        self._add_nav_buttons(back=False, next_text="Get Started →",
                              next_cmd=self._next_step)

    # ─── Step 2: Python Version Check ─────────────────────────────────────────

    def _build_python_check_step(self):
        ctk.CTkLabel(
            self._main_frame,
            text="Python Version Check",
            font=ctk.CTkFont(size=20, weight="bold")
        ).pack(pady=(10, 15))

        major, minor = sys.version_info.major, sys.version_info.minor
        version_str = f"Python {major}.{minor}.{sys.version_info.micro}"
        ok = major >= 3 and minor >= 10
        is_py314_plus = major >= 3 and minor >= 14

        status_color = "#2fa84f" if ok else "#e05252"
        status_icon = "✓" if ok else "✗"
        status_text = "Compatible" if ok else "Incompatible — Python 3.10+ required"

        ctk.CTkLabel(
            self._main_frame,
            text=f"{status_icon}  {version_str}  —  {status_text}",
            font=ctk.CTkFont(size=15, weight="bold"),
            text_color=status_color
        ).pack(pady=(0, 15))

        # Git check
        import shutil
        git_ok = shutil.which("git") is not None
        git_color = "#2fa84f" if git_ok else "#e8a020"
        git_icon = "✓" if git_ok else "⚠"
        git_msg = "git is installed" if git_ok else "git not found — source install unavailable (PyPI install will be used)"

        ctk.CTkLabel(
            self._main_frame,
            text=f"{git_icon}  {git_msg}",
            font=ctk.CTkFont(size=13),
            text_color=git_color
        ).pack(pady=(0, 20))

        if not ok:
            ctk.CTkLabel(
                self._main_frame,
                text="Please install Python 3.10 or higher from python.org\nthen restart this application.",
                font=ctk.CTkFont(size=13),
                text_color="#e05252"
            ).pack(pady=10)
            self._add_nav_buttons(next_cmd=None)
        else:
            if is_py314_plus:
                warn_frame = ctk.CTkFrame(self._main_frame, fg_color="#3a2a00")
                warn_frame.pack(fill="x", pady=(0, 8))
                ctk.CTkLabel(
                    warn_frame,
                    text="\u26a0  Python 3.14+ detected",
                    font=ctk.CTkFont(size=13, weight="bold"),
                    text_color="#e8c040"
                ).pack(anchor="w", padx=12, pady=(8, 2))
                ctk.CTkLabel(
                    warn_frame,
                    text="Some of MarkItDown's optional dependencies (e.g. youtube-transcript-api)\n"
                         "do not yet have releases compatible with Python 3.14. They will be\n"
                         "skipped automatically during install. Everything else will work fine.\n"
                         "Python 3.13 is the recommended version for full compatibility.",
                    font=ctk.CTkFont(size=11),
                    text_color="#e8c040",
                    justify="left"
                ).pack(anchor="w", padx=12, pady=(0, 8))
            else:
                ctk.CTkLabel(
                    self._main_frame,
                    text="Your Python version is compatible. Ready to install MarkItDown.",
                    font=ctk.CTkFont(size=13),
                    text_color="gray"
                ).pack(pady=10)
            self._add_nav_buttons(next_cmd=self._next_step)

    # ─── Step 3: Install Method ────────────────────────────────────────────────

    def _build_install_method_step(self):
        import shutil
        git_ok = shutil.which("git") is not None

        ctk.CTkLabel(
            self._main_frame,
            text="Choose Installation Method",
            font=ctk.CTkFont(size=20, weight="bold")
        ).pack(pady=(10, 5))

        ctk.CTkLabel(
            self._main_frame,
            text="Both methods install the same MarkItDown. Source install is recommended.",
            font=ctk.CTkFont(size=12),
            text_color="gray"
        ).pack(pady=(0, 15))

        self._install_method = ctk.StringVar(value="source" if git_ok else "pypi")

        # Source install option
        source_frame = ctk.CTkFrame(self._main_frame)
        source_frame.pack(fill="x", pady=5)
        ctk.CTkRadioButton(
            source_frame,
            text="  Install from GitHub Source  (Recommended — AutoGen Team official method)",
            variable=self._install_method,
            value="source",
            state="normal" if git_ok else "disabled",
            font=ctk.CTkFont(size=13, weight="bold")
        ).pack(anchor="w", padx=15, pady=(10, 2))
        ctk.CTkLabel(
            source_frame,
            text="    git clone https://github.com/microsoft/markitdown.git\n"
                 "    pip install -e packages/markitdown[all]",
            font=ctk.CTkFont(family="Courier", size=11),
            text_color="gray",
            justify="left"
        ).pack(anchor="w", padx=30, pady=(0, 10))

        # PyPI option
        pypi_frame = ctk.CTkFrame(self._main_frame)
        pypi_frame.pack(fill="x", pady=5)
        ctk.CTkRadioButton(
            pypi_frame,
            text="  Install from PyPI  (Quick install)",
            variable=self._install_method,
            value="pypi",
            font=ctk.CTkFont(size=13)
        ).pack(anchor="w", padx=15, pady=(10, 2))
        ctk.CTkLabel(
            pypi_frame,
            text="    pip install markitdown[all]",
            font=ctk.CTkFont(family="Courier", size=11),
            text_color="gray",
            justify="left"
        ).pack(anchor="w", padx=30, pady=(0, 10))

        # Install location for source — default to the app's own folder
        # so users can just click "Install Here" without browsing.
        app_dir = os.path.dirname(os.path.abspath(
            sys.argv[0] if getattr(sys, 'frozen', False) else __file__
        ))
        # Go up two levels: src/ui/setup_wizard.py -> app root
        app_root = os.path.normpath(os.path.join(app_dir, "..", ".."))
        default_clone_dir = os.path.join(app_root, "markitdown-source")

        self._install_dir = ctk.StringVar(value=default_clone_dir)

        if git_ok:
            dir_frame = ctk.CTkFrame(self._main_frame, fg_color="transparent")
            dir_frame.pack(fill="x", pady=(10, 0))

            ctk.CTkLabel(
                dir_frame,
                text="Source code will be downloaded to:",
                font=ctk.CTkFont(size=12),
                text_color="gray"
            ).pack(anchor="w", pady=(0, 4))

            entry_row = ctk.CTkFrame(dir_frame, fg_color="transparent")
            entry_row.pack(fill="x")
            ctk.CTkEntry(entry_row, textvariable=self._install_dir,
                         width=320).pack(side="left")
            ctk.CTkButton(
                entry_row, text="Install Here", width=110,
                fg_color="#1a6b3a", hover_color="#145530",
                command=lambda: self._install_dir.set(default_clone_dir)
            ).pack(side="left", padx=(6, 4))
            ctk.CTkButton(
                entry_row, text="Browse", width=70,
                fg_color="gray40", hover_color="gray30",
                command=self._browse_install_dir
            ).pack(side="left")

        self._add_nav_buttons(next_text="Install →", next_cmd=self._confirm_install)

    def _browse_install_dir(self):
        from tkinter import filedialog
        d = filedialog.askdirectory(title="Choose install directory")
        if d:
            self._install_dir.set(d)

    def _confirm_install(self):
        self.config["install_method"] = self._install_method.get()
        if hasattr(self, "_install_dir"):
            self.config["markitdown_path"] = self._install_dir.get()
        self._next_step()

    # ─── Step 4: Installation Progress ────────────────────────────────────────

    def _build_install_step(self):
        ctk.CTkLabel(
            self._main_frame,
            text="Installing MarkItDown...",
            font=ctk.CTkFont(size=20, weight="bold")
        ).pack(pady=(10, 10))

        self._progress_bar = ctk.CTkProgressBar(self._main_frame, mode="indeterminate")
        self._progress_bar.pack(fill="x", pady=(0, 10))
        self._progress_bar.start()

        self._log_box = ctk.CTkTextbox(self._main_frame, height=280,
                                       font=ctk.CTkFont(family="Courier", size=11))
        self._log_box.pack(fill="both", expand=True)
        self._log_box.configure(state="disabled")

        self._install_status = ctk.StringVar(value="Starting installation...")
        ctk.CTkLabel(self._main_frame, textvariable=self._install_status,
                     font=ctk.CTkFont(size=12), text_color="gray").pack(pady=5)

        # Run install in background thread
        threading.Thread(target=self._run_install, daemon=True).start()

    def _log(self, text: str):
        """Append a line to the log box (thread-safe)."""
        def _do():
            self._log_box.configure(state="normal")
            self._log_box.insert("end", text + "\n")
            self._log_box.see("end")
            self._log_box.configure(state="disabled")
        self.after(0, _do)

    def _run_install(self):
        from src.config_manager import (
            clone_and_install_markitdown, install_markitdown_pypi, is_markitdown_installed
        )

        method = self.config.get("install_method", "pypi")
        success = False
        self._skipped_extras = []

        try:
            if method == "source":
                target_dir = self.config.get("markitdown_path",
                                              str(Path.home() / "markitdown-source"))
                self._log("Source install selected.")
                self._log(f"Target directory: {target_dir}")
                self._log("-" * 50)
                success, message = clone_and_install_markitdown(
                    target_dir, callback=self._log
                )
                # message is the path on success; skipped is logged inline
            else:
                self._log("PyPI install selected.")
                self._log("Installing MarkItDown core + optional extras individually...")
                self._log("-" * 50)
                success, self._skipped_extras = install_markitdown_pypi(callback=self._log)

            if success:
                self._log("-" * 50)
                self._log("Verifying installation...")
                if is_markitdown_installed():
                    self._log("")
                    self._log("✓ MarkItDown verified successfully!")
                    self.install_success = True
                    self.after(0, lambda: self._install_status.set("Installation complete!"))
                    self.after(0, lambda: self._progress_bar.stop())
                    self.after(0, lambda: self._progress_bar.set(1.0))
                    self.after(1500, self._next_step)
                else:
                    self._log("✗ Verification failed — markitdown could not be imported.")
                    self.after(0, lambda: self._install_status.set("Verification failed."))
                    self.after(0, lambda: self._progress_bar.stop())
            else:
                self._log("✗ Core installation failed. See log above.")
                self.after(0, lambda: self._install_status.set("Installation failed. See log above."))
                self.after(0, lambda: self._progress_bar.stop())

        except Exception as e:
            self._log(f"Unexpected error: {e}")
            self.after(0, lambda: self._progress_bar.stop())

    # ─── Step 5: Complete ─────────────────────────────────────────────────────

    def _build_complete_step(self):
        if self.install_success:
            ctk.CTkLabel(
                self._main_frame,
                text="✓  Setup Complete!",
                font=ctk.CTkFont(size=26, weight="bold"),
                text_color="#2fa84f"
            ).pack(pady=(20, 10))

            ctk.CTkLabel(
                self._main_frame,
                text="MarkItDown is installed and ready to use.",
                font=ctk.CTkFont(size=14),
                text_color="gray"
            ).pack(pady=(0, 20))

            summary = ctk.CTkTextbox(self._main_frame, height=200, wrap="word",
                                     font=ctk.CTkFont(size=13))
            summary.pack(fill="x", pady=(0, 15))
            method = self.config.get("install_method", "pypi")
            method_label = "GitHub source (official AutoGen Team method)" if method == "source" else "PyPI"

            skipped = getattr(self, "_skipped_extras", [])
            skipped_note = ""
            if skipped:
                skipped_note = (
                    f"\nNote: {len(skipped)} optional extra(s) were skipped because they are not\n"
                    f"yet compatible with your Python version ({sys.version_info.major}.{sys.version_info.minor}).\n"
                    f"Skipped: {', '.join(skipped)}\n"
                    "These can be installed manually later when upstream packages are updated.\n"
                )

            summary.insert("end",
                f"Installation method:  {method_label}\n"
                + skipped_note +
                "\nWhat's next:\n"
                "  \u2022 Drag and drop files onto the Convert tab to start converting\n"
                "  \u2022 Visit the Plugins tab to add extra format support\n"
                "  \u2022 Visit Settings to configure your LLM provider (OpenAI, Claude, Gemini, Manus)\n"
                "  \u2022 Re-run this wizard anytime from Settings \u2192 Reinstall MarkItDown"
            )
            summary.configure(state="disabled")

            ctk.CTkButton(
                self._main_frame,
                text="Launch MarkItDown GUI  →",
                font=ctk.CTkFont(size=15, weight="bold"),
                height=45,
                command=self._finish
            ).pack(fill="x", pady=5)
        else:
            ctk.CTkLabel(
                self._main_frame,
                text="⚠  Setup Incomplete",
                font=ctk.CTkFont(size=22, weight="bold"),
                text_color="#e8a020"
            ).pack(pady=(20, 10))

            ctk.CTkLabel(
                self._main_frame,
                text="MarkItDown could not be installed automatically.\n"
                     "You can install it manually and relaunch the app.",
                font=ctk.CTkFont(size=13),
                text_color="gray",
                justify="center"
            ).pack(pady=(0, 15))

            manual_box = ctk.CTkTextbox(self._main_frame, height=120,
                                        font=ctk.CTkFont(family="Courier", size=12))
            manual_box.pack(fill="x")
            manual_box.insert("end",
                "# Option 1 — From source (recommended):\n"
                "git clone https://github.com/microsoft/markitdown.git\n"
                "cd markitdown\n"
                "pip install -e packages/markitdown[all]\n\n"
                "# Option 2 — From PyPI:\n"
                "pip install markitdown[all]"
            )
            manual_box.configure(state="disabled")

            ctk.CTkButton(
                self._main_frame,
                text="Continue Anyway (Limited Functionality)",
                height=40,
                fg_color="gray40",
                command=self._finish
            ).pack(fill="x", pady=(15, 0))

    def _finish(self):
        self.config["first_run"] = False
        from src.config_manager import save_config
        save_config(self.config)
        # Destroy the wizard Toplevel — the root (MainWindow) stays alive.
        self.destroy()
        self.on_complete(self.config)
