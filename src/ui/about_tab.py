"""
MarkItDown GUI — About Tab
"""

import customtkinter as ctk
import webbrowser
from src.constants import APP_NAME, APP_VERSION, APP_GITHUB, APP_AUTOGEN
from src.config_manager import get_markitdown_version


class AboutTab(ctk.CTkFrame):
    """About screen with version info, credits, and links."""

    def __init__(self, parent, config: dict):
        super().__init__(parent, fg_color="transparent")
        self.config = config
        self._build_ui()

    def _build_ui(self):
        scroll = ctk.CTkScrollableFrame(self, label_text="")
        scroll.pack(fill="both", expand=True, padx=15, pady=10)

        # ── App title ─────────────────────────────────────────────────────────
        ctk.CTkLabel(scroll, text=APP_NAME,
                     font=ctk.CTkFont(size=28, weight="bold")).pack(pady=(15, 4))
        ctk.CTkLabel(scroll, text=f"Version {APP_VERSION}",
                     font=ctk.CTkFont(size=13), text_color="gray").pack()

        ctk.CTkFrame(scroll, height=1, fg_color="gray30").pack(fill="x", pady=15)

        # ── GUI Creator ───────────────────────────────────────────────────────
        ctk.CTkLabel(scroll, text="GUI Created By",
                     font=ctk.CTkFont(size=15, weight="bold")).pack()
        ctk.CTkLabel(scroll, text="Dale Meredith",
                     font=ctk.CTkFont(size=20, weight="bold"),
                     text_color="#3a9fd1").pack(pady=(4, 2))
        ctk.CTkLabel(scroll,
                     text="Cybersecurity Trainer  \u2022  Author  \u2022  Speaker",
                     font=ctk.CTkFont(size=12), text_color="gray").pack(pady=(0, 10))

        creator_links = [
            ("\U0001f310  DaleDumbsITDown.com",        "https://www.daledumsitdown.com"),
            ("\U0001f4da  Pluralsight Author Profile",  "https://www.pluralsight.com/authors/dale-meredith"),
        ]
        for label, url in creator_links:
            ctk.CTkButton(
                scroll, text=label, anchor="w",
                fg_color="transparent", hover_color="gray20",
                text_color="#3a9fd1",
                font=ctk.CTkFont(size=13, underline=True),
                command=lambda u=url: webbrowser.open(u)
            ).pack(anchor="w", pady=1)

        # ── Donation button ───────────────────────────────────────────────────
        ctk.CTkFrame(scroll, height=1, fg_color="gray30").pack(fill="x", pady=(12, 10))

        ctk.CTkLabel(
            scroll,
            text="\u2615  Help Me Pay for My AI Credits",
            font=ctk.CTkFont(size=14, weight="bold"),
        ).pack(pady=(0, 6))

        donate_row = ctk.CTkFrame(scroll, fg_color="transparent")
        donate_row.pack(fill="x", pady=(0, 4))
        donate_row.columnconfigure(0, weight=1)
        donate_row.columnconfigure(1, weight=1)

        ctk.CTkButton(
            donate_row,
            text="\U0001f4b3  Donate via PayPal",
            font=ctk.CTkFont(size=13, weight="bold"),
            fg_color="#003087",
            hover_color="#001f5b",
            text_color="white",
            height=42,
            corner_radius=10,
            command=lambda: webbrowser.open("https://www.paypal.biz/dalemeredith")
        ).grid(row=0, column=0, sticky="ew", padx=(0, 5))

        ctk.CTkButton(
            donate_row,
            text="\u2615  Support on Ko-fi",
            font=ctk.CTkFont(size=13, weight="bold"),
            fg_color="#ff5e5b",
            hover_color="#cc4b48",
            text_color="white",
            height=42,
            corner_radius=10,
            command=lambda: webbrowser.open("https://ko-fi.com/superdale")
        ).grid(row=0, column=1, sticky="ew", padx=(5, 0))

        ctk.CTkLabel(
            scroll,
            text="Building and maintaining this tool takes real AI compute time.\n"
                 "Any contribution is genuinely appreciated!",
            font=ctk.CTkFont(size=11),
            text_color="gray",
            justify="center"
        ).pack(pady=(0, 8))

        ctk.CTkFrame(scroll, height=1, fg_color="gray30").pack(fill="x", pady=(0, 15))

        # ── MarkItDown info ───────────────────────────────────────────────────
        ctk.CTkLabel(scroll, text="Powered by Microsoft MarkItDown",
                     font=ctk.CTkFont(size=15, weight="bold")).pack()
        ctk.CTkLabel(scroll, text="Built by the AutoGen Team",
                     font=ctk.CTkFont(size=12), text_color="gray").pack(pady=(2, 10))

        mid_version = get_markitdown_version()
        ctk.CTkLabel(scroll, text=f"Installed MarkItDown version: {mid_version}",
                     font=ctk.CTkFont(size=12), text_color="gray").pack(pady=(0, 15))

        info = ctk.CTkTextbox(scroll, height=160, wrap="word",
                              font=ctk.CTkFont(size=12))
        info.pack(fill="x", pady=(0, 15))
        info.insert("end",
            "MarkItDown is a lightweight Python utility for converting various files to Markdown "
            "for use with LLMs and related text analysis pipelines.\n\n"
            "Supported formats: PDF, Word (DOCX), PowerPoint (PPTX), Excel (XLSX/XLS), "
            "images (EXIF + OCR), audio (transcription), HTML, CSV, JSON, XML, "
            "ZIP archives, YouTube URLs, EPubs, Outlook messages, and more.\n\n"
            "This GUI wrapper was created to make MarkItDown accessible to everyone \u2014 "
            "no command line required."
        )
        info.configure(state="disabled")

        # ── Project links ─────────────────────────────────────────────────────
        ctk.CTkLabel(scroll, text="Project Links",
                     font=ctk.CTkFont(size=14, weight="bold")).pack(anchor="w")

        links = [
            ("MarkItDown GitHub Repository",           APP_GITHUB),
            ("AutoGen Team GitHub",                    APP_AUTOGEN),
            ("Available Plugins (GitHub Topics)",      "https://github.com/topics/markitdown-plugin"),
            ("Report Issues",                          "https://github.com/microsoft/markitdown/issues"),
        ]

        for label, url in links:
            ctk.CTkButton(
                scroll, text=label, anchor="w",
                fg_color="transparent", hover_color="gray20",
                text_color="#3a9fd1",
                font=ctk.CTkFont(size=13, underline=True),
                command=lambda u=url: webbrowser.open(u)
            ).pack(anchor="w", pady=1)

        ctk.CTkFrame(scroll, height=1, fg_color="gray30").pack(fill="x", pady=15)

        # ── License ───────────────────────────────────────────────────────────
        ctk.CTkLabel(scroll,
                     text="MarkItDown is licensed under the MIT License.\n"
                          "Microsoft and AutoGen Team trademarks apply per Microsoft's guidelines.",
                     font=ctk.CTkFont(size=11), text_color="gray",
                     justify="center").pack(pady=5)
