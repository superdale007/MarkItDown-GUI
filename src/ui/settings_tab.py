"""
MarkItDown GUI — Settings Tab
LLM provider configuration, optional dependencies, Azure endpoints, theme, and reinstall.
"""

import customtkinter as ctk
import tkinter as tk
from tkinter import filedialog, messagebox
import webbrowser
import threading
from src.constants import LLM_PROVIDERS, OPTIONAL_DEPS
from src.config_manager import install_package, get_markitdown_version


class SettingsTab(ctk.CTkFrame):
    """Settings interface: LLM, optional deps, Azure, appearance, reinstall."""

    def __init__(self, parent, config: dict, config_save_cb, rerun_wizard_cb):
        super().__init__(parent, fg_color="transparent")
        self.config = config
        self.config_save_cb = config_save_cb
        self.rerun_wizard_cb = rerun_wizard_cb
        self._build_ui()

    def _build_ui(self):
        # Scrollable container for all settings
        scroll = ctk.CTkScrollableFrame(self, label_text="")
        scroll.pack(fill="both", expand=True, padx=15, pady=10)

        ctk.CTkLabel(scroll, text="Settings",
                     font=ctk.CTkFont(size=18, weight="bold")).pack(
            anchor="w", pady=(5, 15))

        self._build_llm_section(scroll)
        self._build_separator(scroll)
        self._build_output_section(scroll)
        self._build_separator(scroll)
        self._build_optional_deps_section(scroll)
        self._build_separator(scroll)
        self._build_azure_section(scroll)
        self._build_separator(scroll)
        self._build_appearance_section(scroll)
        self._build_separator(scroll)
        self._build_about_section(scroll)

    def _build_separator(self, parent):
        ctk.CTkFrame(parent, height=1, fg_color="gray30").pack(
            fill="x", pady=12)

    # ─── LLM Provider ─────────────────────────────────────────────────────────

    def _build_llm_section(self, parent):
        ctk.CTkLabel(parent, text="LLM Provider for Image Descriptions",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")
        ctk.CTkLabel(parent,
                     text="Used for describing images in PPTX/image files and for the markitdown-ocr plugin.",
                     font=ctk.CTkFont(size=11), text_color="gray").pack(anchor="w", pady=(2, 10))

        # Provider selector
        row1 = ctk.CTkFrame(parent, fg_color="transparent")
        row1.pack(fill="x", pady=4)
        ctk.CTkLabel(row1, text="Provider:", width=130,
                     anchor="w").pack(side="left")

        provider_names = ["None"] + list(LLM_PROVIDERS.keys())
        self._provider_var = ctk.StringVar(
            value=self.config.get("llm", {}).get("provider", "None")
        )
        self._provider_menu = ctk.CTkOptionMenu(
            row1, values=provider_names,
            variable=self._provider_var,
            width=220,
            command=self._on_provider_change
        )
        self._provider_menu.pack(side="left")

        # API Key
        row2 = ctk.CTkFrame(parent, fg_color="transparent")
        row2.pack(fill="x", pady=4)
        self._key_label_var = ctk.StringVar(value="API Key:")
        ctk.CTkLabel(row2, textvariable=self._key_label_var,
                     width=130, anchor="w").pack(side="left")
        self._api_key_var = ctk.StringVar(
            value=self.config.get("llm", {}).get("api_key", "")
        )
        self._api_key_entry = ctk.CTkEntry(
            row2, textvariable=self._api_key_var,
            show="*", width=320,
            placeholder_text="Paste your API key here"
        )
        self._api_key_entry.pack(side="left")

        self._show_key_var = ctk.BooleanVar(value=False)
        ctk.CTkCheckBox(row2, text="Show", variable=self._show_key_var,
                        command=self._toggle_key_visibility,
                        width=60).pack(side="left", padx=6)

        self._get_key_btn = ctk.CTkButton(
            row2, text="Get Key", width=80,
            fg_color="gray40", hover_color="gray30",
            command=self._open_key_docs
        )
        self._get_key_btn.pack(side="left", padx=4)

        # Model
        row3 = ctk.CTkFrame(parent, fg_color="transparent")
        row3.pack(fill="x", pady=4)
        ctk.CTkLabel(row3, text="Model:", width=130, anchor="w").pack(side="left")
        self._model_var = ctk.StringVar(
            value=self.config.get("llm", {}).get("model", "")
        )
        self._model_entry = ctk.CTkEntry(
            row3, textvariable=self._model_var,
            width=220, placeholder_text="e.g. gpt-4o"
        )
        self._model_entry.pack(side="left")

        self._model_menu = ctk.CTkOptionMenu(
            row3, values=[""], width=180,
            command=lambda v: self._model_var.set(v)
        )
        self._model_menu.pack(side="left", padx=6)

        # Base URL (for Custom provider)
        row4 = ctk.CTkFrame(parent, fg_color="transparent")
        row4.pack(fill="x", pady=4)
        ctk.CTkLabel(row4, text="Base URL:", width=130, anchor="w").pack(side="left")
        self._base_url_var = ctk.StringVar(
            value=self.config.get("llm", {}).get("base_url", "")
        )
        self._base_url_entry = ctk.CTkEntry(
            row4, textvariable=self._base_url_var,
            width=380, placeholder_text="https://api.openai.com/v1 (auto-filled per provider)"
        )
        self._base_url_entry.pack(side="left")

        # Save LLM button
        ctk.CTkButton(parent, text="Save LLM Settings", width=160,
                      command=self._save_llm).pack(anchor="w", pady=(8, 0))

        # Initialize display for current provider
        self._on_provider_change(self._provider_var.get())

    def _on_provider_change(self, provider: str):
        if provider == "None":
            self._model_menu.configure(values=[""])
            self._model_menu.set("")
            self._key_label_var.set("API Key:")
            self._base_url_entry.configure(state="normal")
            return

        cfg = LLM_PROVIDERS.get(provider, {})
        self._key_label_var.set(cfg.get("key_label", "API Key:") + ":")
        models = cfg.get("models", [])
        if models:
            self._model_menu.configure(values=models)
            if not self._model_var.get() or self._model_var.get() not in models:
                self._model_menu.set(models[0])
                self._model_var.set(models[0])
        else:
            self._model_menu.configure(values=[""])

        # Auto-fill base URL
        base = cfg.get("base_url", "")
        if provider == "Manus":
            import os
            base = os.environ.get("OPENAI_API_BASE", "(auto-detected from environment)")
        self._base_url_var.set(base)

        # Disable base URL for non-custom providers
        if provider == "Custom":
            self._base_url_entry.configure(state="normal")
        else:
            self._base_url_entry.configure(state="disabled")

    def _toggle_key_visibility(self):
        self._api_key_entry.configure(
            show="" if self._show_key_var.get() else "*"
        )

    def _open_key_docs(self):
        provider = self._provider_var.get()
        cfg = LLM_PROVIDERS.get(provider, {})
        url = cfg.get("docs_url", "")
        if url:
            webbrowser.open(url)

    def _save_llm(self):
        provider = self._provider_var.get()
        cfg = LLM_PROVIDERS.get(provider, {})
        base = self._base_url_var.get().strip()
        if provider != "Custom" and provider != "None":
            base = cfg.get("base_url", "")

        self.config["llm"] = {
            "provider": provider,
            "api_key": self._api_key_var.get().strip(),
            "model": self._model_var.get().strip(),
            "base_url": base,
        }
        self.config_save_cb(self.config)
        self._show_toast("LLM settings saved.")

    # ─── Output Settings ──────────────────────────────────────────────────────

    def _build_output_section(self, parent):
        ctk.CTkLabel(parent, text="Output Settings",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")

        row1 = ctk.CTkFrame(parent, fg_color="transparent")
        row1.pack(fill="x", pady=6)
        ctk.CTkLabel(row1, text="Default output folder:",
                     width=160, anchor="w").pack(side="left")
        self._out_dir_var = ctk.StringVar(
            value=self.config.get("output_dir", "")
        )
        ctk.CTkEntry(row1, textvariable=self._out_dir_var,
                     width=300).pack(side="left")
        ctk.CTkButton(row1, text="Browse", width=70,
                      fg_color="gray40", hover_color="gray30",
                      command=self._browse_output).pack(side="left", padx=5)

        row2 = ctk.CTkFrame(parent, fg_color="transparent")
        row2.pack(fill="x", pady=4)
        ctk.CTkLabel(row2, text="Filename template:",
                     width=160, anchor="w").pack(side="left")
        self._template_var = ctk.StringVar(
            value=self.config.get("filename_template", "{name}_converted")
        )
        ctk.CTkEntry(row2, textvariable=self._template_var, width=220).pack(side="left")
        ctk.CTkLabel(row2, text="  {name} = original filename without extension",
                     font=ctk.CTkFont(size=11), text_color="gray").pack(side="left")

        ctk.CTkButton(parent, text="Save Output Settings", width=180,
                      command=self._save_output).pack(anchor="w", pady=(8, 0))

    def _browse_output(self):
        d = filedialog.askdirectory(title="Select default output folder")
        if d:
            self._out_dir_var.set(d)

    def _save_output(self):
        self.config["output_dir"] = self._out_dir_var.get().strip()
        self.config["filename_template"] = self._template_var.get().strip()
        self.config_save_cb(self.config)
        self._show_toast("Output settings saved.")

    # ─── Optional Dependencies ────────────────────────────────────────────────

    def _build_optional_deps_section(self, parent):
        ctk.CTkLabel(parent, text="Format Support (Built-in Extras)",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")
        ctk.CTkLabel(parent,
                     text=(
                         "These are MarkItDown's own built-in optional format extras — NOT plugins. "
                         "Each adds support for reading a specific file type. "
                         "Installing runs: pip install markitdown[format]"
                     ),
                     font=ctk.CTkFont(size=11), text_color="gray",
                     wraplength=820, justify="left").pack(
            anchor="w", pady=(2, 10))

        installed = self.config.get("optional_deps_installed", [])
        self._dep_status_labels: dict[str, ctk.CTkLabel] = {}
        self._dep_install_buttons: dict[str, ctk.CTkButton] = {}

        grid = ctk.CTkFrame(parent, fg_color="transparent")
        grid.pack(fill="x")

        col = 0
        row = 0
        for key, dep in OPTIONAL_DEPS.items():
            card = ctk.CTkFrame(grid, corner_radius=6)
            card.grid(row=row, column=col, padx=4, pady=4, sticky="ew")
            grid.columnconfigure(col, weight=1)

            ctk.CTkLabel(card, text=dep["label"],
                         font=ctk.CTkFont(size=12, weight="bold")).pack(
                anchor="w", padx=10, pady=(8, 2))
            ctk.CTkLabel(card, text=dep["description"],
                         font=ctk.CTkFont(size=11), text_color="gray",
                         wraplength=180).pack(anchor="w", padx=10, pady=(0, 4))

            already_installed = key in installed
            status_text = "Installed ✓" if already_installed else "Not installed"
            status_color = "#2fa84f" if already_installed else "gray"
            status_lbl = ctk.CTkLabel(card, text=status_text,
                                      font=ctk.CTkFont(size=11),
                                      text_color=status_color)
            status_lbl.pack(anchor="w", padx=10)
            self._dep_status_labels[key] = status_lbl

            btn = ctk.CTkButton(
                card,
                text="Installed ✓" if already_installed else "Install",
                width=100,
                fg_color="#1a5c2a" if already_installed else ["#3B8ED0", "#1F6AA5"],
                hover_color="#1a5c2a" if already_installed else ["#36719F", "#144870"],
                state="disabled" if already_installed else "normal",
                command=lambda k=key, d=dep: self._install_dep(k, d)
            )
            btn.pack(anchor="w", padx=10, pady=(4, 8))
            self._dep_install_buttons[key] = btn

            col += 1
            if col >= 3:
                col = 0
                row += 1

        ctk.CTkButton(parent, text="Install ALL Format Extras", width=200,
                      fg_color="#1a3a6b", hover_color="#15305a",
                      command=self._install_all_deps).pack(anchor="w", pady=(10, 0))

    def _install_dep(self, key: str, dep: dict):
        # Disable button immediately to show work is in progress
        btn_ref = self._dep_install_buttons.get(key)
        if btn_ref and btn_ref.winfo_exists():
            btn_ref.configure(text="Installing...", state="disabled", fg_color="gray40")

        def _run():
            success, _ = install_package(dep["package"])
            if success:
                installed = self.config.get("optional_deps_installed", [])
                if key not in installed:
                    installed.append(key)
                self.config["optional_deps_installed"] = installed
                self.config_save_cb(self.config)
                def _update_success(k=key):
                    self._dep_status_labels[k].configure(
                        text="Installed ✓", text_color="#2fa84f")
                    b = self._dep_install_buttons.get(k)
                    if b and b.winfo_exists():
                        b.configure(text="Installed ✓", fg_color="#1a5c2a",
                                    hover_color="#1a5c2a", state="disabled")
                self.after(0, _update_success)
            else:
                # Reset button on failure
                def _reset(k=key):
                    b = self._dep_install_buttons.get(k)
                    if b and b.winfo_exists():
                        b.configure(text="Install", state="normal",
                                    fg_color=["#3B8ED0", "#1F6AA5"],
                                    hover_color=["#36719F", "#144870"])
                self.after(0, _reset)
        threading.Thread(target=_run, daemon=True).start()

    def _install_all_deps(self):
        def _run():
            for key, dep in OPTIONAL_DEPS.items():
                # Skip already installed
                if key in self.config.get("optional_deps_installed", []):
                    continue
                b = self._dep_install_buttons.get(key)
                if b and b.winfo_exists():
                    self.after(0, lambda btn=b: btn.configure(
                        text="Installing...", state="disabled", fg_color="gray40"))
                success, _ = install_package(dep["package"])
                if success:
                    installed = self.config.get("optional_deps_installed", [])
                    if key not in installed:
                        installed.append(key)
                    self.config["optional_deps_installed"] = installed
                    def _update(k=key):
                        self._dep_status_labels[k].configure(
                            text="Installed ✓", text_color="#2fa84f")
                        btn = self._dep_install_buttons.get(k)
                        if btn and btn.winfo_exists():
                            btn.configure(text="Installed ✓", fg_color="#1a5c2a",
                                          hover_color="#1a5c2a", state="disabled")
                    self.after(0, _update)
            self.config_save_cb(self.config)
        threading.Thread(target=_run, daemon=True).start()

    # ─── Azure Section ────────────────────────────────────────────────────────

    def _build_azure_section(self, parent):
        ctk.CTkLabel(parent, text="Azure Integration (Optional)",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")
        ctk.CTkLabel(parent,
                     text="For higher-quality cloud-based document conversion. Leave blank to use local conversion.",
                     font=ctk.CTkFont(size=11), text_color="gray").pack(
            anchor="w", pady=(2, 10))

        azure = self.config.get("azure", {})

        row1 = ctk.CTkFrame(parent, fg_color="transparent")
        row1.pack(fill="x", pady=4)
        ctk.CTkLabel(row1, text="Document Intelligence endpoint:",
                     width=240, anchor="w").pack(side="left")
        self._docintel_var = ctk.StringVar(value=azure.get("docintel_endpoint", ""))
        ctk.CTkEntry(row1, textvariable=self._docintel_var,
                     width=320, placeholder_text="https://...cognitiveservices.azure.com/").pack(side="left")

        row2 = ctk.CTkFrame(parent, fg_color="transparent")
        row2.pack(fill="x", pady=4)
        ctk.CTkLabel(row2, text="Content Understanding endpoint:",
                     width=240, anchor="w").pack(side="left")
        self._cu_endpoint_var = ctk.StringVar(value=azure.get("cu_endpoint", ""))
        ctk.CTkEntry(row2, textvariable=self._cu_endpoint_var,
                     width=320, placeholder_text="https://...cognitiveservices.azure.com/").pack(side="left")

        row3 = ctk.CTkFrame(parent, fg_color="transparent")
        row3.pack(fill="x", pady=4)
        ctk.CTkLabel(row3, text="Custom analyzer ID (optional):",
                     width=240, anchor="w").pack(side="left")
        self._cu_analyzer_var = ctk.StringVar(value=azure.get("cu_analyzer_id", ""))
        ctk.CTkEntry(row3, textvariable=self._cu_analyzer_var,
                     width=220, placeholder_text="my-invoice-analyzer").pack(side="left")

        ctk.CTkButton(parent, text="Save Azure Settings", width=180,
                      command=self._save_azure).pack(anchor="w", pady=(8, 0))

    def _save_azure(self):
        self.config["azure"] = {
            "docintel_endpoint": self._docintel_var.get().strip(),
            "cu_endpoint": self._cu_endpoint_var.get().strip(),
            "cu_analyzer_id": self._cu_analyzer_var.get().strip(),
        }
        self.config_save_cb(self.config)
        self._show_toast("Azure settings saved.")

    # ─── Appearance ───────────────────────────────────────────────────────────

    def _build_appearance_section(self, parent):
        ctk.CTkLabel(parent, text="Appearance",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")

        row = ctk.CTkFrame(parent, fg_color="transparent")
        row.pack(fill="x", pady=6)
        ctk.CTkLabel(row, text="Theme:", width=80, anchor="w").pack(side="left")

        self._theme_var = ctk.StringVar(value=self.config.get("theme", "dark").capitalize())
        ctk.CTkSegmentedButton(
            row, values=["Dark", "Light", "System"],
            variable=self._theme_var,
            command=self._apply_theme
        ).pack(side="left")

    def _apply_theme(self, value: str):
        ctk.set_appearance_mode(value.lower())
        self.config["theme"] = value.lower()
        self.config_save_cb(self.config)

    # ─── About / Reinstall ────────────────────────────────────────────────────

    def _build_about_section(self, parent):
        ctk.CTkLabel(parent, text="About & Maintenance",
                     font=ctk.CTkFont(size=15, weight="bold")).pack(anchor="w")

        version_str = get_markitdown_version()
        ctk.CTkLabel(parent,
                     text=f"MarkItDown version: {version_str}",
                     font=ctk.CTkFont(size=12), text_color="gray").pack(
            anchor="w", pady=(4, 8))

        btn_row = ctk.CTkFrame(parent, fg_color="transparent")
        btn_row.pack(anchor="w", pady=4)

        ctk.CTkButton(
            btn_row, text="MarkItDown GitHub", width=160,
            fg_color="gray40", hover_color="gray30",
            command=lambda: webbrowser.open("https://github.com/microsoft/markitdown")
        ).pack(side="left", padx=(0, 8))

        ctk.CTkButton(
            btn_row, text="AutoGen Team", width=130,
            fg_color="gray40", hover_color="gray30",
            command=lambda: webbrowser.open("https://github.com/microsoft/autogen")
        ).pack(side="left", padx=(0, 8))

        ctk.CTkButton(
            btn_row, text="Reinstall / Update MarkItDown", width=220,
            fg_color="#3a1a6b", hover_color="#2e1555",
            command=self.rerun_wizard_cb
        ).pack(side="left")

    # ─── Helpers ──────────────────────────────────────────────────────────────

    def _show_toast(self, msg: str):
        """Brief status message — uses a temporary label."""
        toast = ctk.CTkLabel(self, text=f"  ✓  {msg}  ",
                             fg_color="#1a4a2a", corner_radius=6,
                             font=ctk.CTkFont(size=12))
        toast.place(relx=0.5, rely=0.97, anchor="s")
        self.after(2500, toast.destroy)

    def refresh_config(self, config: dict):
        self.config = config
        self._provider_var.set(config.get("llm", {}).get("provider", "None"))
        self._api_key_var.set(config.get("llm", {}).get("api_key", ""))
        self._model_var.set(config.get("llm", {}).get("model", ""))
        self._out_dir_var.set(config.get("output_dir", ""))
        self._template_var.set(config.get("filename_template", "{name}_converted"))
        self._theme_var.set(config.get("theme", "dark").capitalize())
