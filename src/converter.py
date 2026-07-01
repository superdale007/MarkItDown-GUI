"""
MarkItDown GUI — Converter Module
Wraps the MarkItDown Python API with GUI-friendly threading and config support.
"""

import os
import sys
import threading
from pathlib import Path
from dataclasses import dataclass, field
from typing import Optional, Callable


@dataclass
class ConversionJob:
    """Represents a single file conversion job."""
    file_path: str
    output_dir: str
    filename_template: str = "{name}_converted"
    status: str = "queued"       # queued | running | done | error
    result_text: str = ""
    output_path: str = ""
    error_msg: str = ""
    progress: float = 0.0


def _build_markitdown(config: dict):
    """
    Instantiate a MarkItDown object using the current config.
    Handles LLM client injection for all supported providers.
    """
    try:
        from markitdown import MarkItDown
    except ImportError:
        raise RuntimeError(
            "MarkItDown is not installed. Please run the setup wizard."
        )

    kwargs = {}

    # Enable plugins if configured
    kwargs["enable_plugins"] = config.get("enable_plugins", False)

    # LLM configuration
    llm_cfg = config.get("llm", {})
    provider = llm_cfg.get("provider", "None")
    api_key = llm_cfg.get("api_key", "").strip()
    model = llm_cfg.get("model", "").strip()
    base_url = llm_cfg.get("base_url", "").strip()

    if provider != "None" and api_key:
        try:
            from openai import OpenAI
            # Inline provider base URLs to avoid any sys.path dependency
            _PROVIDER_BASE_URLS = {
                "OpenAI": "https://api.openai.com/v1",
                "Claude (Anthropic)": "https://api.anthropic.com/v1/",
                "Gemini (Google)": "https://generativelanguage.googleapis.com/v1beta/openai/",
                "Manus": "",
                "Custom": "",
            }
            LLM_PROVIDERS = {k: {"base_url": v} for k, v in _PROVIDER_BASE_URLS.items()}

            # Manus: use environment variable base_url if not overridden
            if provider == "Manus":
                env_base = os.environ.get("OPENAI_API_BASE", "")
                env_key = os.environ.get("OPENAI_API_KEY", api_key)
                client = OpenAI(
                    api_key=env_key,
                    base_url=env_base if env_base else None
                )
            else:
                provider_cfg = LLM_PROVIDERS.get(provider, {})
                effective_base = base_url or provider_cfg.get("base_url", "")
                client_kwargs = {"api_key": api_key}
                if effective_base:
                    client_kwargs["base_url"] = effective_base
                client = OpenAI(**client_kwargs)

            kwargs["llm_client"] = client
            if model:
                kwargs["llm_model"] = model
        except ImportError:
            pass  # openai not installed — skip LLM

    # Azure Document Intelligence
    azure = config.get("azure", {})
    if azure.get("docintel_endpoint"):
        kwargs["docintel_endpoint"] = azure["docintel_endpoint"]

    # Azure Content Understanding
    if azure.get("cu_endpoint"):
        kwargs["cu_endpoint"] = azure["cu_endpoint"]
        if azure.get("cu_analyzer_id"):
            kwargs["cu_analyzer_id"] = azure["cu_analyzer_id"]

    return MarkItDown(**kwargs)


def convert_file(job: ConversionJob, config: dict,
                 on_progress: Optional[Callable] = None) -> ConversionJob:
    """
    Convert a single file. Updates job in-place and returns it.
    on_progress(job) is called after status changes.
    """
    job.status = "running"
    job.progress = 0.1
    if on_progress:
        on_progress(job)

    try:
        md = _build_markitdown(config)
        job.progress = 0.3
        if on_progress:
            on_progress(job)

        result = md.convert(job.file_path)
        job.progress = 0.8
        if on_progress:
            on_progress(job)

        # Use text_content (older API) or markdown (newer API)
        text = getattr(result, "text_content", None) or getattr(result, "markdown", "")

        # Run post-processing cleanup if enabled
        cleanup_opts = config.get("cleanup", {})
        if cleanup_opts.get("enabled", False):
            try:
                from src.markdown_cleaner import clean_markdown
                text = clean_markdown(text, options=cleanup_opts)
            except Exception:
                pass  # Never let cleanup break a successful conversion

        job.result_text = text

        # Determine output path
        src_path = Path(job.file_path)
        template = job.filename_template or "{name}_converted"
        out_name = template.replace("{name}", src_path.stem) + ".md"
        out_dir = Path(job.output_dir)
        out_dir.mkdir(parents=True, exist_ok=True)
        out_path = out_dir / out_name

        with open(out_path, "w", encoding="utf-8") as f:
            f.write(text)

        job.output_path = str(out_path)
        job.status = "done"
        job.progress = 1.0

    except Exception as e:
        job.status = "error"
        job.error_msg = str(e)
        job.progress = 0.0

    if on_progress:
        on_progress(job)

    return job


def convert_url(url: str, config: dict) -> tuple:
    """
    Convert a URL (including YouTube) to Markdown.
    Returns (success: bool, text: str).
    """
    try:
        md = _build_markitdown(config)
        result = md.convert(url)
        text = getattr(result, "text_content", None) or getattr(result, "markdown", "")
        return True, text
    except Exception as e:
        return False, str(e)


class BatchConverter:
    """
    Manages a queue of ConversionJobs and runs them sequentially in a background thread.
    """

    def __init__(self, config: dict, on_job_update: Optional[Callable] = None,
                 on_batch_complete: Optional[Callable] = None):
        self.config = config
        self.on_job_update = on_job_update
        self.on_batch_complete = on_batch_complete
        self.jobs: list[ConversionJob] = []
        self._thread: Optional[threading.Thread] = None
        self._running = False

    def add_job(self, file_path: str) -> ConversionJob:
        job = ConversionJob(
            file_path=file_path,
            output_dir=self.config.get("output_dir", str(Path.home() / "Documents")),
            filename_template=self.config.get("filename_template", "{name}_converted"),
        )
        self.jobs.append(job)
        return job

    def start(self):
        if self._running:
            return
        self._running = True
        self._thread = threading.Thread(target=self._run_all, daemon=True)
        self._thread.start()

    def _run_all(self):
        for job in self.jobs:
            if job.status == "queued":
                convert_file(job, self.config, on_progress=self.on_job_update)
        self._running = False
        if self.on_batch_complete:
            self.on_batch_complete(self.jobs)

    def clear_completed(self):
        self.jobs = [j for j in self.jobs if j.status not in ("done", "error")]

    @property
    def is_running(self) -> bool:
        return self._running
