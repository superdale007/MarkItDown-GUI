"""
MarkItDown GUI — Main Application Window
"""

import customtkinter as ctk
from src.constants import APP_NAME, APP_VERSION
from src.config_manager import save_config, get_markitdown_version
from src.ui.convert_tab import ConvertTab
from src.ui.plugins_tab import PluginsTab
from src.ui.settings_tab import SettingsTab
from src.ui.about_tab import AboutTab


class MainWindow(ctk.CTk):
    def __init__(self, config: dict):
        super().__init__()

        self.config_data = config

        ctk.set_appearance_mode(config.get("theme", "dark"))
        ctk.set_default_color_theme("blue")

        self.title(f"{APP_NAME} v{APP_VERSION}")
        self.geometry("1100x720")
        self.minsize(900, 600)

        self.protocol("WM_DELETE_WINDOW", self._on_close)

        # Center on screen
        self.update_idletasks()
        x = (self.winfo_screenwidth() // 2) - 550
        y = (self.winfo_screenheight() // 2) - 360
        self.geometry(f"+{x}+{y}")

        self._build_layout()
        self._show_tab("convert")

    def _on_close(self):
        self.quit()
        self.destroy()

    def refresh_config(self, config: dict):
        self.config_data = config
        save_config(config)

    def _build_layout(self):
        # ── Sidebar ──────────────────────────────────────────────────────────
        self._sidebar = ctk.CTkFrame(self, width=200, corner_radius=0)
        self._sidebar.pack(side="left", fill="y")
        self._sidebar.pack_propagate(False)

        ctk.CTkLabel(
            self._sidebar,
            text="MarkItDown",
            font=ctk.CTkFont(size=18, weight="bold")
        ).pack(pady=(20, 2), padx=15)
        ctk.CTkLabel(
            self._sidebar,
            text="GUI",
            font=ctk.CTkFont(size=13),
            text_color="gray"
        ).pack(pady=(0, 20), padx=15)

        self._nav_buttons: dict[str, ctk.CTkButton] = {}
        nav_items = [
            ("convert",  "\u2b07  Convert"),
            ("plugins",  "\U0001f50c  Plugins"),
            ("settings", "\u2699  Settings"),
            ("about",    "\u2139  About"),
        ]
        for key, label in nav_items:
            btn = ctk.CTkButton(
                self._sidebar,
                text=label,
                anchor="w",
                height=40,
                fg_color="transparent",
                hover_color="gray25",
                text_color=("gray10", "gray90"),
                font=ctk.CTkFont(size=13),
                command=lambda k=key: self._show_tab(k)
            )
            btn.pack(fill="x", padx=10, pady=2)
            self._nav_buttons[key] = btn

        ctk.CTkFrame(self._sidebar, fg_color="transparent").pack(fill="y", expand=True)

        mid_ver = get_markitdown_version()
        ctk.CTkLabel(
            self._sidebar,
            text=f"MarkItDown {mid_ver}",
            font=ctk.CTkFont(size=10),
            text_color="gray50"
        ).pack(pady=(0, 5))
        ctk.CTkLabel(
            self._sidebar,
            text="github.com/microsoft/markitdown",
            font=ctk.CTkFont(size=9),
            text_color="gray50"
        ).pack(pady=(0, 15))

        # ── Content area ─────────────────────────────────────────────────────
        self._content = ctk.CTkFrame(self, corner_radius=0, fg_color="transparent")
        self._content.pack(side="left", fill="both", expand=True)

        self._tabs: dict[str, ctk.CTkFrame] = {
            "convert": ConvertTab(
                self._content, self.config_data, self._save_config
            ),
            "plugins": PluginsTab(
                self._content, self.config_data, self._save_config
            ),
            "settings": SettingsTab(
                self._content, self.config_data, self._save_config,
                rerun_wizard_cb=self._rerun_wizard
            ),
            "about": AboutTab(
                self._content, self.config_data
            ),
        }

    def _show_tab(self, key: str):
        for tab_key, tab in self._tabs.items():
            if tab_key == key:
                tab.pack(fill="both", expand=True)
            else:
                tab.pack_forget()

        for btn_key, btn in self._nav_buttons.items():
            if btn_key == key:
                btn.configure(fg_color=("gray75", "gray25"))
            else:
                btn.configure(fg_color="transparent")

    def _save_config(self, config: dict):
        self.config_data = config
        save_config(config)
        for tab in self._tabs.values():
            if hasattr(tab, "refresh_config"):
                tab.refresh_config(config)

    def _rerun_wizard(self):
        from src.ui.setup_wizard import SetupWizard
        self.config_data["first_run"] = True

        def on_done(cfg):
            self.config_data = cfg
            self._save_config(cfg)

        SetupWizard(self, self.config_data, on_done)
