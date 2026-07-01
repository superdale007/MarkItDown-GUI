"""
MarkItDown GUI — Application Constants
"""

APP_NAME = "MarkItDown GUI"
APP_VERSION = "1.0.0"
APP_AUTHOR = "Dale (Cybersecurity Trainer/Author)"
APP_GITHUB = "https://github.com/microsoft/markitdown"
APP_AUTOGEN = "https://github.com/microsoft/autogen"

MARKITDOWN_REPO = "https://github.com/microsoft/markitdown.git"
MARKITDOWN_PYPI = "markitdown[all]"
MARKITDOWN_SOURCE_INSTALL = "packages/markitdown[all]"

PLUGIN_GITHUB_SEARCH = "https://github.com/topics/markitdown-plugin"

# LLM Provider configurations
LLM_PROVIDERS = {
    "OpenAI": {
        "base_url": "https://api.openai.com/v1",
        "models": ["gpt-4o", "gpt-4o-mini", "gpt-4-turbo", "gpt-3.5-turbo"],
        "key_label": "OpenAI API Key",
        "key_env": "OPENAI_API_KEY",
        "docs_url": "https://platform.openai.com/api-keys",
    },
    "Claude (Anthropic)": {
        "base_url": "https://api.anthropic.com/v1/",
        "models": ["claude-opus-4-5", "claude-sonnet-4-5", "claude-haiku-3-5"],
        "key_label": "Anthropic API Key",
        "key_env": "ANTHROPIC_API_KEY",
        "docs_url": "https://console.anthropic.com/settings/keys",
    },
    "Gemini (Google)": {
        "base_url": "https://generativelanguage.googleapis.com/v1beta/openai/",
        "models": ["gemini-2.0-flash", "gemini-1.5-pro", "gemini-1.5-flash"],
        "key_label": "Google AI API Key",
        "key_env": "GOOGLE_API_KEY",
        "docs_url": "https://aistudio.google.com/app/apikey",
    },
    "Manus": {
        "base_url": "",  # Auto-detected from OPENAI_API_BASE env var
        "models": ["auto"],
        "key_label": "Manus API Key",
        "key_env": "OPENAI_API_KEY",
        "docs_url": "https://manus.im",
    },
    "Custom": {
        "base_url": "",
        "models": [],
        "key_label": "API Key",
        "key_env": "",
        "docs_url": "",
    },
}

# Optional dependency groups
OPTIONAL_DEPS = {
    "pdf": {"label": "PDF Files", "package": "markitdown[pdf]", "description": "Convert PDF documents"},
    "docx": {"label": "Word (DOCX)", "package": "markitdown[docx]", "description": "Convert Word documents"},
    "pptx": {"label": "PowerPoint (PPTX)", "package": "markitdown[pptx]", "description": "Convert PowerPoint files"},
    "xlsx": {"label": "Excel (XLSX)", "package": "markitdown[xlsx]", "description": "Convert Excel spreadsheets"},
    "xls": {"label": "Excel (XLS)", "package": "markitdown[xls]", "description": "Convert older Excel files"},
    "outlook": {"label": "Outlook (MSG)", "package": "markitdown[outlook]", "description": "Convert Outlook messages"},
    "audio-transcription": {"label": "Audio Transcription", "package": "markitdown[audio-transcription]", "description": "Transcribe WAV/MP3 audio files"},
    "youtube-transcription": {"label": "YouTube Transcription", "package": "markitdown[youtube-transcription]", "description": "Fetch YouTube video transcripts"},
    "az-doc-intel": {"label": "Azure Document Intelligence", "package": "markitdown[az-doc-intel]", "description": "High-quality cloud PDF/document conversion"},
    "az-content-understanding": {"label": "Azure Content Understanding", "package": "markitdown[az-content-understanding]", "description": "Multimodal cloud conversion (audio, video, docs)"},
}

# Supported file extensions for drag-and-drop
SUPPORTED_EXTENSIONS = [
    ".pdf", ".docx", ".doc", ".pptx", ".ppt",
    ".xlsx", ".xls", ".csv", ".json", ".xml",
    ".html", ".htm", ".txt", ".md",
    ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".tiff", ".webp",
    ".mp3", ".wav",
    ".zip", ".epub", ".msg",
]

# Known true MarkItDown plugins
# These register themselves via the 'markitdown.converters' entry point,
# which is the official MarkItDown plugin mechanism. Only packages that use
# this entry point will appear in the "Installed Plugins" list.
KNOWN_PLUGINS = [
    {
        "name": "markitdown-ocr",
        "description": "Adds OCR support to PDF, DOCX, PPTX, and XLSX — extracts text from embedded images using LLM Vision. Requires an LLM API key configured in Settings.",
        "github": "https://github.com/microsoft/markitdown",
        "requires_llm": True,
        "pip_name": "markitdown-ocr",
    },
    {
        "name": "markitdown-plasmate",
        "description": "Converts live URLs via Plasmate instead of BeautifulSoup — produces 10–100x fewer tokens. Great for web page conversion.",
        "github": "https://github.com/plasmate-labs/markitdown-plasmate",
        "requires_llm": False,
        "pip_name": "markitdown-plasmate",
    },
]
