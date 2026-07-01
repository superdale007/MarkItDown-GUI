"""
MarkItDown GUI — Convert Tab
Drag-and-drop file conversion with batch queue, live Markdown preview,
and post-processing cleanup options.
"""

import customtkinter as ctk
import tkinter as tk
from tkinter import filedialog, messagebox
import threading
import os
import re
from pathlib import Path

from src.converter import BatchConverter, ConversionJob, convert_url
from src.constants import SUPPORTED_EXTENSIONS


# Status colors
STATUS_COLORS = {
    "queued":  "#888888",
    "running": "#3a9fd1",
    "done":    "#2fa84f",
    "error":   "#e05252",
}
STATUS_ICONS = {
    "queued":  "○",
    "running": "⟳",
    "done":    "✓",
    "error":   "✗",
}


class ConvertTab(ctk.CTkFrame):
    """Main conversion interface with drag-and-drop, queue, and preview."""

    def __init__(self, parent, config: dict, config_save_cb):
        super().__init__(parent, fg_color="transparent")
        self.config = config
        self.config_save_cb = config_save_cb
        self.batch = BatchConverter(
            config=self.config,
            on_job_update=self._on_job_update,
            on_batch_complete=self._on_batch_complete,
        )
        self._job_rows: dict[str, ctk.CTkFrame] = {}
        self._selected_job: ConversionJob | None = None

        self._build_ui()

    def _build_ui(self):
        # ── Top toolbar ──────────────────────────────────────────────────────
        toolbar = ctk.CTkFrame(self, fg_color="transparent")
        toolbar.pack(fill="x", padx=15, pady=(10, 5))

        ctk.CTkLabel(toolbar, text="Convert Files to Markdown",
                     font=ctk.CTkFont(size=18, weight="bold")).pack(side="left")

        self._convert_btn = ctk.CTkButton(
            toolbar, text="▶  Convert All", width=130,
            command=self._start_conversion
        )
        self._convert_btn.pack(side="right", padx=5)

        ctk.CTkButton(
            toolbar, text="Clear Done", width=100,
            fg_color="gray40", hover_color="gray30",
            command=self._clear_done
        ).pack(side="right", padx=5)

        ctk.CTkButton(
            toolbar, text="+ Add Files", width=100,
            fg_color="gray40", hover_color="gray30",
            command=self._browse_files
        ).pack(side="right", padx=5)

        # ── URL bar ──────────────────────────────────────────────────────────
        url_frame = ctk.CTkFrame(self, fg_color="transparent")
        url_frame.pack(fill="x", padx=15, pady=(0, 8))

        ctk.CTkLabel(url_frame, text="URL / YouTube:",
                     font=ctk.CTkFont(size=12)).pack(side="left", padx=(0, 8))
        self._url_var = ctk.StringVar()
        ctk.CTkEntry(url_frame, textvariable=self._url_var,
                     placeholder_text="https://... or YouTube URL",
                     width=400).pack(side="left")
        ctk.CTkButton(url_frame, text="Convert URL", width=110,
                      command=self._convert_url).pack(side="left", padx=8)

        # ── Main split: left = drop zone + queue, right = preview ────────────
        split = ctk.CTkFrame(self, fg_color="transparent")
        split.pack(fill="both", expand=True, padx=15, pady=(0, 5))
        split.columnconfigure(0, weight=1)
        split.columnconfigure(1, weight=1)
        split.rowconfigure(0, weight=1)

        # Left panel
        left = ctk.CTkFrame(split)
        left.grid(row=0, column=0, sticky="nsew", padx=(0, 6))
        left.rowconfigure(2, weight=1)
        left.columnconfigure(0, weight=1)

        # File zone header
        file_zone = ctk.CTkFrame(
            left, height=70, corner_radius=12,
            border_width=2, border_color="#3a9fd1",
            fg_color="#1a2535"
        )
        file_zone.grid(row=0, column=0, sticky="ew", padx=10, pady=(10, 5))
        file_zone.pack_propagate(False)

        file_inner = ctk.CTkFrame(file_zone, fg_color="transparent")
        file_inner.place(relx=0.5, rely=0.5, anchor="center")

        ctk.CTkLabel(file_inner,
                     text='Click  "+ Add Files"  to add files for conversion',
                     font=ctk.CTkFont(size=14, weight="bold"),
                     text_color="#3a9fd1").pack()
        ctk.CTkLabel(file_inner,
                     text="PDF · DOCX · PPTX · XLSX · Images · Audio · HTML · ZIP · and more",
                     font=ctk.CTkFont(size=11), text_color="gray").pack()

        # Queue header
        queue_header = ctk.CTkFrame(left, fg_color="transparent")
        queue_header.grid(row=1, column=0, sticky="ew", padx=10, pady=(5, 2))
        ctk.CTkLabel(queue_header, text="Conversion Queue",
                     font=ctk.CTkFont(size=13, weight="bold")).pack(side="left")
        self._queue_count_label = ctk.CTkLabel(
            queue_header, text="0 files", text_color="gray",
            font=ctk.CTkFont(size=12)
        )
        self._queue_count_label.pack(side="right")

        # Queue scroll area
        self._queue_scroll = ctk.CTkScrollableFrame(left, label_text="")
        self._queue_scroll.grid(row=2, column=0, sticky="nsew", padx=10, pady=(0, 10))

        # Empty state label
        self._empty_label = ctk.CTkLabel(
            self._queue_scroll,
            text="No files added yet.\nDrop files above or click '+ Add Files'.",
            text_color="gray", font=ctk.CTkFont(size=12), justify="center"
        )
        self._empty_label.pack(pady=30)

        # Right panel — Markdown preview
        right = ctk.CTkFrame(split)
        right.grid(row=0, column=1, sticky="nsew", padx=(6, 0))
        right.rowconfigure(1, weight=1)
        right.columnconfigure(0, weight=1)

        preview_header = ctk.CTkFrame(right, fg_color="transparent")
        preview_header.grid(row=0, column=0, sticky="ew", padx=10, pady=(10, 5))
        ctk.CTkLabel(preview_header, text="Markdown Preview",
                     font=ctk.CTkFont(size=13, weight="bold")).pack(side="left")

        self._copy_btn = ctk.CTkButton(
            preview_header, text="Copy", width=60,
            fg_color="gray40", hover_color="gray30",
            command=self._copy_preview
        )
        self._copy_btn.pack(side="right", padx=2)

        self._save_btn = ctk.CTkButton(
            preview_header, text="Save As...", width=80,
            fg_color="gray40", hover_color="gray30",
            command=self._save_preview
        )
        self._save_btn.pack(side="right", padx=2)

        self._preview_label = ctk.CTkLabel(
            preview_header, text="", text_color="gray",
            font=ctk.CTkFont(size=11)
        )
        self._preview_label.pack(side="left", padx=10)

        self._preview_box = ctk.CTkTextbox(
            right, wrap="word",
            font=ctk.CTkFont(family="Courier", size=12)
        )
        self._preview_box.grid(row=1, column=0, sticky="nsew", padx=10, pady=(0, 10))
        self._preview_box.insert("end",
            "Select a completed conversion from the queue\nto preview the Markdown output here.")
        self._preview_box.configure(state="disabled")

        # ── Output dir + status bar ──────────────────────────────────────────
        out_bar = ctk.CTkFrame(self, fg_color="transparent")
        out_bar.pack(fill="x", padx=15, pady=(0, 4))

        ctk.CTkLabel(out_bar, text="Output folder:",
                     font=ctk.CTkFont(size=12)).pack(side="left", padx=(0, 8))
        self._out_dir_var = ctk.StringVar(
            value=self.config.get("output_dir", str(Path.home() / "Documents"))
        )
        ctk.CTkEntry(out_bar, textvariable=self._out_dir_var,
                     width=350).pack(side="left")
        ctk.CTkButton(out_bar, text="Browse", width=70,
                      fg_color="gray40", hover_color="gray30",
                      command=self._browse_output_dir).pack(side="left", padx=5)

        # Status + progress on the right
        status_right = ctk.CTkFrame(out_bar, fg_color="transparent")
        status_right.pack(side="right")

        self._status_label = ctk.CTkLabel(
            status_right, text="Ready", text_color="gray",
            font=ctk.CTkFont(size=12)
        )
        self._status_label.pack(anchor="e")

        # Progress bar — always in layout, height toggled to show/hide
        self._progress_bar = ctk.CTkProgressBar(
            status_right, width=160, mode="determinate", height=8
        )
        self._progress_bar.set(0)
        self._progress_bar.pack(anchor="e", pady=(2, 0))
        self._progress_bar.pack_forget()
        self._progress_pulse_id = None

        # ── Cleanup Options panel ────────────────────────────────────────────
        self._build_cleanup_panel()

    def _build_cleanup_panel(self):
        """Build the collapsible cleanup options panel at the bottom."""
        cleanup_cfg = self.config.get("cleanup", {})

        panel_frame = ctk.CTkFrame(self, corner_radius=8)
        panel_frame.pack(fill="x", padx=15, pady=(0, 10))

        # Header row with toggle
        header = ctk.CTkFrame(panel_frame, fg_color="transparent")
        header.pack(fill="x", padx=10, pady=(6, 4))

        ctk.CTkLabel(header, text="✨  Markdown Cleanup",
                     font=ctk.CTkFont(size=13, weight="bold")).pack(side="left")

        self._cleanup_enabled_var = ctk.BooleanVar(
            value=cleanup_cfg.get("enabled", False)
        )
        ctk.CTkSwitch(
            header, text="Enable",
            variable=self._cleanup_enabled_var,
            command=self._save_cleanup_config,
            width=48
        ).pack(side="right")

        ctk.CTkLabel(
            header,
            text="Post-process converted Markdown to remove noise (headers, footers, page numbers, etc.)",
            font=ctk.CTkFont(size=11), text_color="gray"
        ).pack(side="left", padx=12)

        # Options grid
        opts_frame = ctk.CTkFrame(panel_frame, fg_color="transparent")
        opts_frame.pack(fill="x", padx=10, pady=(0, 8))

        self._cleanup_vars: dict[str, ctk.BooleanVar] = {}

        options = [
            ("remove_header_footer",   "Remove repeated headers/footers",   True),
            ("remove_page_numbers",    "Remove page numbers",                True),
            ("remove_repeated_lines",  "Remove other repeated lines",        True),
            ("remove_hyphenation",     "Fix hyphenated line breaks",         True),
            ("collapse_blank_lines",   "Collapse excessive blank lines",     True),
            ("fix_broken_lines",       "Merge broken mid-sentence lines",    False),
            ("clean_table_formatting", "Fix malformed table rows",           True),
            ("remove_horizontal_rules","Remove excessive horizontal rules",  False),
        ]

        for i, (key, label, default) in enumerate(options):
            var = ctk.BooleanVar(value=cleanup_cfg.get(key, default))
            self._cleanup_vars[key] = var
            col = i % 4
            row = i // 4
            ctk.CTkCheckBox(
                opts_frame, text=label, variable=var,
                font=ctk.CTkFont(size=11),
                command=self._save_cleanup_config
            ).grid(row=row, column=col, sticky="w", padx=10, pady=2)

        # Threshold row
        thresh_frame = ctk.CTkFrame(panel_frame, fg_color="transparent")
        thresh_frame.pack(fill="x", padx=10, pady=(0, 8))
        ctk.CTkLabel(thresh_frame,
                     text="Repetition threshold (min occurrences to consider a line repetitive):",
                     font=ctk.CTkFont(size=11), text_color="gray").pack(side="left")
        self._threshold_var = ctk.StringVar(
            value=str(cleanup_cfg.get("repeat_threshold", 3))
        )
        thresh_entry = ctk.CTkEntry(thresh_frame, textvariable=self._threshold_var,
                                    width=50)
        thresh_entry.pack(side="left", padx=8)
        thresh_entry.bind("<FocusOut>", lambda e: self._save_cleanup_config())

    def _save_cleanup_config(self):
        """Persist cleanup settings to config."""
        cleanup = {"enabled": self._cleanup_enabled_var.get()}
        for key, var in self._cleanup_vars.items():
            cleanup[key] = var.get()
        try:
            cleanup["repeat_threshold"] = int(self._threshold_var.get())
        except ValueError:
            cleanup["repeat_threshold"] = 3
        self.config["cleanup"] = cleanup
        self.config_save_cb(self.config)

    # ─── Progress bar helpers ─────────────────────────────────────────────────

    def _progress_show(self):
        """Show and start pulsing the progress bar."""
        self._progress_bar.pack(anchor="e", pady=(2, 0))
        self._progress_bar.configure(mode="indeterminate")
        self._progress_bar.start()

    def _progress_hide(self):
        """Stop and hide the progress bar."""
        self._progress_bar.stop()
        self._progress_bar.configure(mode="determinate")
        self._progress_bar.set(0)
        self._progress_bar.pack_forget()


    # ─── File Management ──────────────────────────────────────────────────────

    def _browse_files(self):
        top = self.winfo_toplevel()
        top.lift()
        top.focus_force()
        ext_list = " ".join(f"*{e}" for e in SUPPORTED_EXTENSIONS)
        files = filedialog.askopenfilenames(
            parent=top,
            title="Select files to convert",
            filetypes=[("Supported files", ext_list), ("All files", "*.*")]
        )
        for f in files:
            self._add_file(f)

    def _add_file(self, file_path: str):
        """Add a file to the batch queue and create a queue row."""
        existing_paths = [j.file_path for j in self.batch.jobs]
        if file_path in existing_paths:
            return
        self.config["output_dir"] = self._out_dir_var.get()
        self.batch.config = self.config
        job = self.batch.add_job(file_path)
        self._add_queue_row(job)
        self._update_queue_count()

    def _add_queue_row(self, job: ConversionJob):
        """Add a row to the queue scroll frame for a job."""
        if self._empty_label.winfo_exists():
            self._empty_label.pack_forget()

        row = ctk.CTkFrame(self._queue_scroll, corner_radius=6)
        row.pack(fill="x", pady=2, padx=2)
        row.columnconfigure(1, weight=1)

        icon_label = ctk.CTkLabel(
            row, text=STATUS_ICONS[job.status],
            font=ctk.CTkFont(size=14),
            text_color=STATUS_COLORS[job.status],
            width=24
        )
        icon_label.grid(row=0, column=0, padx=(8, 4), pady=6)

        fname = Path(job.file_path).name
        name_label = ctk.CTkLabel(
            row, text=fname, anchor="w",
            font=ctk.CTkFont(size=12)
        )
        name_label.grid(row=0, column=1, sticky="ew", padx=4, pady=6)

        status_label = ctk.CTkLabel(
            row, text=job.status.capitalize(),
            font=ctk.CTkFont(size=11),
            text_color=STATUS_COLORS[job.status],
            width=70
        )
        status_label.grid(row=0, column=2, padx=4)

        remove_btn = ctk.CTkButton(
            row, text="✕", width=28, height=24,
            fg_color="transparent", hover_color="gray30",
            font=ctk.CTkFont(size=11),
            command=lambda j=job, r=row: self._remove_job(j, r)
        )
        remove_btn.grid(row=0, column=3, padx=(4, 8))

        for widget in [row, name_label, status_label]:
            widget.bind("<Button-1>", lambda e, j=job: self._select_job(j))

        row._job = job
        row._icon_label = icon_label
        row._status_label = status_label
        self._job_rows[job.file_path] = row

    def _remove_job(self, job: ConversionJob, row: ctk.CTkFrame):
        if job in self.batch.jobs:
            self.batch.jobs.remove(job)
        if job.file_path in self._job_rows:
            del self._job_rows[job.file_path]
        row.destroy()
        self._update_queue_count()
        if not self.batch.jobs:
            self._empty_label.pack(pady=30)

    def _update_queue_count(self):
        n = len(self.batch.jobs)
        self._queue_count_label.configure(text=f"{n} file{'s' if n != 1 else ''}")

    def _clear_done(self):
        to_remove = [j for j in self.batch.jobs if j.status in ("done", "error")]
        for job in to_remove:
            if job.file_path in self._job_rows:
                self._job_rows[job.file_path].destroy()
                del self._job_rows[job.file_path]
        self.batch.clear_completed()
        self._update_queue_count()
        if not self.batch.jobs:
            self._empty_label.pack(pady=30)

    # ─── Conversion ───────────────────────────────────────────────────────────

    def _start_conversion(self):
        if not self.batch.jobs:
            messagebox.showinfo("No Files", "Add files to the queue first.")
            return
        if self.batch.is_running:
            return

        self.config["output_dir"] = self._out_dir_var.get()
        self.batch.config = self.config
        for job in self.batch.jobs:
            if job.status == "queued":
                job.output_dir = self.config["output_dir"]

        self._convert_btn.configure(state="disabled", text="Converting...")
        self._status_label.configure(text="Converting...", text_color="#3a9fd1")
        self._progress_show()
        self.batch.start()

    def _on_job_update(self, job: ConversionJob):
        self.after(0, lambda: self._update_job_row(job))

    def _update_job_row(self, job: ConversionJob):
        row = self._job_rows.get(job.file_path)
        if row and row.winfo_exists():
            row._icon_label.configure(
                text=STATUS_ICONS[job.status],
                text_color=STATUS_COLORS[job.status]
            )
            row._status_label.configure(
                text=job.status.capitalize(),
                text_color=STATUS_COLORS[job.status]
            )

    def _on_batch_complete(self, jobs: list):
        self.after(0, self._batch_done_ui)

    def _batch_done_ui(self):
        done = sum(1 for j in self.batch.jobs if j.status == "done")
        errors = sum(1 for j in self.batch.jobs if j.status == "error")
        self._convert_btn.configure(state="normal", text="▶  Convert All")
        self._progress_hide()
        msg = f"Done: {done} converted"
        if errors:
            msg += f", {errors} failed"
        self._status_label.configure(
            text=msg,
            text_color="#2fa84f" if not errors else "#e8a020"
        )

    # ─── URL Conversion ───────────────────────────────────────────────────────

    def _convert_url(self):
        url = self._url_var.get().strip()
        if not url:
            return
        self._status_label.configure(text="Converting URL...", text_color="#3a9fd1")
        self._progress_show()

        def _run():
            success, text = convert_url(url, self.config)
            self.after(0, lambda: self._url_result(success, text, url))

        threading.Thread(target=_run, daemon=True).start()

    def _url_result(self, success: bool, text: str, url: str):
        self._progress_hide()
        if success:
            self._show_preview(text, label=url)
            self._status_label.configure(text="URL converted", text_color="#2fa84f")
        else:
            self._status_label.configure(text=f"URL error: {text[:60]}", text_color="#e05252")

    # ─── Preview ──────────────────────────────────────────────────────────────

    def _select_job(self, job: ConversionJob):
        self._selected_job = job
        if job.status == "done" and job.result_text:
            self._show_preview(job.result_text, label=Path(job.file_path).name)
        elif job.status == "error":
            self._show_preview(f"Error: {job.error_msg}", label="Error")
        else:
            self._show_preview("", label="Waiting...")

    def _show_preview(self, text: str, label: str = ""):
        self._preview_box.configure(state="normal")
        self._preview_box.delete("1.0", "end")
        self._preview_box.insert("end", text)
        self._preview_box.configure(state="disabled")
        self._preview_label.configure(text=label)

    def _copy_preview(self):
        text = self._preview_box.get("1.0", "end").strip()
        if text:
            self.clipboard_clear()
            self.clipboard_append(text)

    def _save_preview(self):
        text = self._preview_box.get("1.0", "end").strip()
        if not text:
            return
        path = filedialog.asksaveasfilename(
            defaultextension=".md",
            filetypes=[("Markdown", "*.md"), ("Text", "*.txt"), ("All", "*.*")],
            title="Save Markdown As"
        )
        if path:
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)

    # ─── Output Directory ─────────────────────────────────────────────────────

    def _browse_output_dir(self):
        d = filedialog.askdirectory(title="Select output folder")
        if d:
            self._out_dir_var.set(d)
            self.config["output_dir"] = d
            self.config_save_cb(self.config)

    def refresh_config(self, config: dict):
        self.config = config
        self.batch.config = config
        self._out_dir_var.set(config.get("output_dir", ""))
