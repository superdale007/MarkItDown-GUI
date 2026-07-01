"""
MarkItDown GUI — Plugins Tab
Manage installed MarkItDown plugins: detect, install, enable/disable.

NOTE: This tab manages TRUE MarkItDown plugins — packages that register
themselves via the 'markitdown.converters' Python entry point. These are
different from MarkItDown's built-in optional format extras (PDF, DOCX, etc.)
which are managed in Settings → Format Support.
"""

import customtkinter as ctk
import tkinter as tk
from tkinter import messagebox
import threading
import webbrowser
from src.constants import KNOWN_PLUGINS, PLUGIN_GITHUB_SEARCH
from src.config_manager import get_installed_plugins, install_package


class PluginsTab(ctk.CTkFrame):
    """Plugin management interface."""

    def __init__(self, parent, config: dict, config_save_cb):
        super().__init__(parent, fg_color="transparent")
        self.config = config
        self.config_save_cb = config_save_cb
        self._installed_plugins: list[str] = []
        # Store references to Install buttons so we can update them
        self._install_buttons: dict[str, ctk.CTkButton] = {}
        self._build_ui()
        # Defer the background refresh until the Tk mainloop is running.
        self.after(500, self._refresh_plugins)

    def _build_ui(self):
        # ── Header ───────────────────────────────────────────────────────────
        header = ctk.CTkFrame(self, fg_color="transparent")
        header.pack(fill="x", padx=15, pady=(10, 5))

        ctk.CTkLabel(header, text="Plugin Manager",
                     font=ctk.CTkFont(size=18, weight="bold")).pack(side="left")

        ctk.CTkButton(
            header, text="⟳  Refresh", width=100,
            fg_color="gray40", hover_color="gray30",
            command=self._refresh_plugins
        ).pack(side="right", padx=5)

        ctk.CTkButton(
            header, text="Find More Plugins on GitHub", width=210,
            fg_color="#1a6b3a", hover_color="#145530",
            command=lambda: webbrowser.open(PLUGIN_GITHUB_SEARCH)
        ).pack(side="right", padx=5)

        # ── What is a plugin? explanation ────────────────────────────────────
        info_frame = ctk.CTkFrame(self, corner_radius=8, fg_color="#1a2535")
        info_frame.pack(fill="x", padx=15, pady=(0, 8))

        ctk.CTkLabel(
            info_frame,
            text="What is a Plugin vs. a Format Extra?",
            font=ctk.CTkFont(size=13, weight="bold"),
            text_color="#3a9fd1"
        ).pack(anchor="w", padx=14, pady=(10, 2))

        ctk.CTkLabel(
            info_frame,
            text=(
                "Plugins are third-party packages that extend MarkItDown by registering new converters "
                "via the 'markitdown.plugin' or 'markitdown.converters' entry point. "
                "They appear in the Installed Plugins list below after installation and a Refresh.\n\n"
                "Format Extras (PDF, DOCX, PPTX, etc.) are MarkItDown's own built-in optional format "
                "support \u2014 those are managed in Settings \u2192 Format Support, not here.\n\n"
                "\u26a0  'Requires LLM' means the plugin uses the LLM provider you configure in "
                "Settings \u2192 LLM Configuration (OpenAI, Claude, Gemini, etc.). "
                "No local AI software is needed \u2014 it calls the cloud API you already have set up."
            ),
            font=ctk.CTkFont(size=11), text_color="gray",
            wraplength=820, justify="left"
        ).pack(anchor="w", padx=14, pady=(0, 10))

        # ── Enable plugins global toggle ─────────────────────────────────────
        toggle_frame = ctk.CTkFrame(self)
        toggle_frame.pack(fill="x", padx=15, pady=(0, 10))

        ctk.CTkLabel(
            toggle_frame,
            text="Enable Plugins During Conversion",
            font=ctk.CTkFont(size=14, weight="bold")
        ).pack(side="left", padx=15, pady=12)

        self._plugins_enabled_var = ctk.BooleanVar(
            value=self.config.get("enable_plugins", False)
        )
        ctk.CTkSwitch(
            toggle_frame,
            text="",
            variable=self._plugins_enabled_var,
            command=self._toggle_plugins
        ).pack(side="right", padx=15)

        ctk.CTkLabel(
            toggle_frame,
            text="Plugins are disabled by default per MarkItDown's security design.",
            font=ctk.CTkFont(size=11),
            text_color="gray"
        ).pack(side="left", padx=(0, 10))

        # ── Main split ───────────────────────────────────────────────────────
        split = ctk.CTkFrame(self, fg_color="transparent")
        split.pack(fill="both", expand=True, padx=15, pady=(0, 10))
        split.columnconfigure(0, weight=1)
        split.columnconfigure(1, weight=1)
        split.rowconfigure(0, weight=1)

        # Left: installed plugins
        left = ctk.CTkFrame(split)
        left.grid(row=0, column=0, sticky="nsew", padx=(0, 6))
        left.rowconfigure(1, weight=1)
        left.columnconfigure(0, weight=1)

        left_header = ctk.CTkFrame(left, fg_color="transparent")
        left_header.grid(row=0, column=0, sticky="ew", padx=12, pady=(10, 5))
        ctk.CTkLabel(left_header, text="Installed Plugins",
                     font=ctk.CTkFont(size=14, weight="bold")).pack(side="left")
        self._installed_count_label = ctk.CTkLabel(
            left_header, text="", text_color="gray",
            font=ctk.CTkFont(size=11)
        )
        self._installed_count_label.pack(side="left", padx=8)

        self._installed_scroll = ctk.CTkScrollableFrame(left)
        self._installed_scroll.grid(row=1, column=0, sticky="nsew", padx=8, pady=(0, 8))

        self._no_plugins_label = ctk.CTkLabel(
            self._installed_scroll,
            text="No MarkItDown plugins detected.\n\nInstall a plugin from the list on the right,\nthen click ⟳ Refresh.",
            text_color="gray", font=ctk.CTkFont(size=12), justify="center"
        )
        self._no_plugins_label.pack(pady=30)

        # Right: known plugins + custom install
        right = ctk.CTkFrame(split)
        right.grid(row=0, column=1, sticky="nsew", padx=(6, 0))
        right.rowconfigure(1, weight=1)
        right.columnconfigure(0, weight=1)

        ctk.CTkLabel(right, text="Available Plugins",
                     font=ctk.CTkFont(size=14, weight="bold")).grid(
            row=0, column=0, sticky="w", padx=12, pady=(10, 5))

        self._available_scroll = ctk.CTkScrollableFrame(right)
        self._available_scroll.grid(row=1, column=0, sticky="nsew", padx=8, pady=(0, 5))

        # Known plugins list
        for plugin in KNOWN_PLUGINS:
            self._add_known_plugin_card(plugin)

        # Custom install row
        custom_frame = ctk.CTkFrame(right, fg_color="transparent")
        custom_frame.grid(row=2, column=0, sticky="ew", padx=8, pady=(0, 8))

        ctk.CTkLabel(custom_frame, text="Install by name:",
                     font=ctk.CTkFont(size=12)).pack(side="left", padx=(0, 6))
        self._custom_pkg_var = ctk.StringVar()
        ctk.CTkEntry(custom_frame, textvariable=self._custom_pkg_var,
                     placeholder_text="e.g. markitdown-ocr",
                     width=200).pack(side="left")
        ctk.CTkButton(custom_frame, text="Install", width=80,
                      command=self._install_custom).pack(side="left", padx=6)

        # ── Install log ──────────────────────────────────────────────────────
        log_frame = ctk.CTkFrame(self, fg_color="transparent")
        log_frame.pack(fill="x", padx=15, pady=(0, 8))

        ctk.CTkLabel(log_frame, text="Install Log:",
                     font=ctk.CTkFont(size=12)).pack(side="left", padx=(0, 8))

        self._log_box = ctk.CTkTextbox(log_frame, height=80,
                                       font=ctk.CTkFont(family="Courier", size=11))
        self._log_box.pack(fill="x", expand=True)
        self._log_box.configure(state="disabled")

    # ─── Known Plugin Cards ───────────────────────────────────────────────────

    def _add_known_plugin_card(self, plugin: dict):
        card = ctk.CTkFrame(self._available_scroll, corner_radius=8)
        card.pack(fill="x", pady=4, padx=2)

        top = ctk.CTkFrame(card, fg_color="transparent")
        top.pack(fill="x", padx=12, pady=(8, 2))

        ctk.CTkLabel(top, text=plugin["name"],
                     font=ctk.CTkFont(size=13, weight="bold")).pack(side="left")

        if plugin.get("requires_llm"):
            ctk.CTkLabel(top, text="Requires LLM",
                         font=ctk.CTkFont(size=10),
                         text_color="#e8a020").pack(side="right")

        ctk.CTkLabel(card, text=plugin["description"],
                     font=ctk.CTkFont(size=11), text_color="gray",
                     wraplength=260, justify="left").pack(
            anchor="w", padx=12, pady=(0, 6))

        btn_row = ctk.CTkFrame(card, fg_color="transparent")
        btn_row.pack(fill="x", padx=12, pady=(0, 8))

        pip_name = plugin.get("pip_name", plugin["name"])

        install_btn = ctk.CTkButton(
            btn_row, text="Install", width=90,
            command=lambda n=pip_name, b=None: self._install_plugin(n, install_btn)
        )
        # Fix the late-binding closure: reassign command now that btn exists
        install_btn.configure(
            command=lambda n=pip_name: self._install_plugin(n, install_btn)
        )
        install_btn.pack(side="left", padx=(0, 6))

        ctk.CTkButton(
            btn_row, text="GitHub", width=70,
            fg_color="gray40", hover_color="gray30",
            command=lambda u=plugin["github"]: webbrowser.open(u)
        ).pack(side="left")

        # Store reference so we can update it after install
        self._install_buttons[pip_name] = install_btn

    # ─── Installed Plugins List ───────────────────────────────────────────────

    def _refresh_plugins(self):
        """Detect installed plugins in background thread."""
        def _run():
            plugins = get_installed_plugins()
            try:
                self.after(0, lambda: self._update_installed_list(plugins))
            except RuntimeError:
                pass

        threading.Thread(target=_run, daemon=True).start()

    def _update_installed_list(self, plugins: list[str]):
        self._installed_plugins = plugins

        # Update install button states for known plugins
        for pip_name, btn in self._install_buttons.items():
            if btn.winfo_exists():
                if pip_name in plugins:
                    btn.configure(
                        text="Installed ✓",
                        fg_color="#1a5c2a",
                        hover_color="#1a5c2a",
                        state="disabled"
                    )
                else:
                    btn.configure(
                        text="Install",
                        fg_color=["#3B8ED0", "#1F6AA5"],
                        hover_color=["#36719F", "#144870"],
                        state="normal"
                    )

        # Update count label
        count = len(plugins)
        self._installed_count_label.configure(
            text=f"({count} found)" if count else ""
        )

        # Clear existing rows
        for widget in self._installed_scroll.winfo_children():
            widget.destroy()

        if not plugins:
            ctk.CTkLabel(
                self._installed_scroll,
                text="No MarkItDown plugins detected.\n\nInstall a plugin from the list on the right,\nthen click ⟳ Refresh.",
                text_color="gray", font=ctk.CTkFont(size=12), justify="center"
            ).pack(pady=30)
            return

        for name in plugins:
            self._add_installed_row(name)

    def _add_installed_row(self, name: str):
        row = ctk.CTkFrame(self._installed_scroll, corner_radius=6)
        row.pack(fill="x", pady=2, padx=2)

        ctk.CTkLabel(row, text="✓", text_color="#2fa84f",
                     font=ctk.CTkFont(size=14), width=24).pack(side="left", padx=(8, 4))
        ctk.CTkLabel(row, text=name, font=ctk.CTkFont(size=12),
                     anchor="w").pack(side="left", fill="x", expand=True, padx=4, pady=8)
        ctk.CTkButton(
            row, text="Uninstall", width=80,
            fg_color="#5c1a1a", hover_color="#7a2020",
            font=ctk.CTkFont(size=11),
            command=lambda n=name: self._uninstall_plugin(n)
        ).pack(side="right", padx=8)

    # ─── Install / Uninstall ──────────────────────────────────────────────────

    def _install_plugin(self, name: str, btn: ctk.CTkButton = None):
        self._log(f"Installing {name}...")
        if btn and btn.winfo_exists():
            btn.configure(text="Installing...", state="disabled",
                          fg_color="gray40")
        threading.Thread(
            target=self._do_install, args=(name, btn), daemon=True
        ).start()

    def _install_custom(self):
        name = self._custom_pkg_var.get().strip()
        if not name:
            return
        self._log(f"Installing {name}...")
        threading.Thread(
            target=self._do_install, args=(name, None), daemon=True
        ).start()
        self._custom_pkg_var.set("")

    def _do_install(self, name: str, btn: ctk.CTkButton = None):
        success, output = install_package(name, callback=self._log)
        if success:
            self._log(f"✓ {name} installed successfully.")
            # Update button to green "Installed ✓"
            if btn and btn.winfo_exists():
                self.after(0, lambda: btn.configure(
                    text="Installed ✓",
                    fg_color="#1a5c2a",
                    hover_color="#1a5c2a",
                    state="disabled"
                ))
            # Refresh the installed list
            self.after(0, self._refresh_plugins)
        else:
            self._log(f"✗ Failed to install {name}.")
            # Reset button back to Install
            if btn and btn.winfo_exists():
                self.after(0, lambda: btn.configure(
                    text="Install",
                    fg_color=["#3B8ED0", "#1F6AA5"],
                    hover_color=["#36719F", "#144870"],
                    state="normal"
                ))

    def _uninstall_plugin(self, name: str):
        if not messagebox.askyesno(
            "Uninstall Plugin",
            f"Uninstall {name}?\nThis will run: pip uninstall {name}"
        ):
            return

        def _run():
            import subprocess, sys
            self._log(f"Uninstalling {name}...")
            result = subprocess.run(
                [sys.executable, "-m", "pip", "uninstall", "-y", name],
                capture_output=True, text=True
            )
            if result.returncode == 0:
                self._log(f"✓ {name} uninstalled.")
            else:
                self._log(f"✗ Uninstall failed: {result.stderr.strip()}")
            self.after(0, self._refresh_plugins)

        threading.Thread(target=_run, daemon=True).start()

    # ─── Toggle ───────────────────────────────────────────────────────────────

    def _toggle_plugins(self):
        self.config["enable_plugins"] = self._plugins_enabled_var.get()
        self.config_save_cb(self.config)

    # ─── Log ──────────────────────────────────────────────────────────────────

    def _log(self, text: str):
        def _do():
            self._log_box.configure(state="normal")
            self._log_box.insert("end", text + "\n")
            self._log_box.see("end")
            self._log_box.configure(state="disabled")
        self.after(0, _do)

    def refresh_config(self, config: dict):
        self.config = config
        self._plugins_enabled_var.set(config.get("enable_plugins", False))
