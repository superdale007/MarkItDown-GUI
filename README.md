# MarkItDown GUI

A cross-platform desktop GUI for [Microsoft MarkItDown](https://github.com/microsoft/markitdown) — built by the [AutoGen Team](https://github.com/microsoft/autogen).

Convert PDFs, Word docs, PowerPoints, Excel sheets, images, audio files, YouTube URLs, and more to clean Markdown — no command line required.

---

## What is MarkItDown?

MarkItDown is a lightweight Python utility that converts virtually any file format into Markdown, making content ready for LLMs, RAG pipelines, or plain reading. It was built by Microsoft's AutoGen Team and is available at [github.com/microsoft/markitdown](https://github.com/microsoft/markitdown).

---

## Features

- **Drag-and-drop conversion** — drop any supported file directly onto the app
- **Batch queue** — convert multiple files at once with per-file status tracking
- **Live Markdown preview** — see the output side-by-side as files convert
- **URL conversion** — paste any URL or YouTube link to convert it directly
- **Plugin manager** — install, enable, and disable third-party MarkItDown plugins
- **Multi-LLM support** — configure OpenAI, Claude (Anthropic), Gemini (Google), or Manus for image descriptions and OCR
- **Optional dependency installer** — add format support (PDF, audio, YouTube, Azure) from inside the app
- **First-run setup wizard** — installs MarkItDown from the official GitHub source automatically
- **Cross-platform** — runs on Windows, macOS, and Linux
- **Dark/light theme** toggle

### Supported File Formats

| Category | Formats |
|---|---|
| Documents | PDF, DOCX, DOC, PPTX, PPT, XLSX, XLS |
| Web | HTML, HTM, URLs |
| Data | CSV, JSON, XML |
| Images | PNG, JPG, JPEG, GIF, BMP, TIFF, WEBP |
| Audio | MP3, WAV |
| Archives | ZIP, EPUB |
| Email | MSG (Outlook) |
| Video | YouTube URLs |

---

## Requirements

- **Python 3.10 or higher** — [python.org/downloads](https://www.python.org/downloads/)
- **git** — [git-scm.com](https://git-scm.com/) (required for source install; optional for PyPI install)

---

## Quick Start

### Step 1 — Clone this repo

```bash
git clone https://github.com/YOUR_USERNAME/markitdown-gui.git
cd markitdown-gui
```

### Step 2 — Run the launcher

**Linux / macOS:**
```bash
bash run.sh
```

**Windows:**
```
Double-click run.bat
```

Or run directly:
```bash
python app.py
```

The launcher will automatically install the required GUI packages (`customtkinter`, `tkinterdnd2`, `openai`) if they are not already present, then launch the app.

### Step 3 — Follow the Setup Wizard

On first launch, the setup wizard will guide you through installing MarkItDown. It follows the **official AutoGen Team installation instructions**:

**Source install (recommended):**
```bash
git clone https://github.com/microsoft/markitdown.git
cd markitdown
pip install -e packages/markitdown[all]
```

**PyPI install (quick):**
```bash
pip install markitdown[all]
```

The wizard handles this automatically — you just choose your preferred method.

---

## Manual Dependency Install

If you prefer to install dependencies yourself before running:

```bash
pip install -r requirements.txt
```

Then install MarkItDown separately using one of the methods above.

---

## LLM Configuration

MarkItDown can use an LLM to describe images embedded in files (PPTX, images) and to power the `markitdown-ocr` plugin. Configure your provider in **Settings**.

| Provider | Notes |
|---|---|
| **OpenAI** | Uses `gpt-4o` or any OpenAI model |
| **Claude (Anthropic)** | Uses the OpenAI-compatible endpoint at `api.anthropic.com/v1/` |
| **Gemini (Google)** | Uses the OpenAI-compatible endpoint at `generativelanguage.googleapis.com/v1beta/openai/` |
| **Manus** | Auto-detected from environment variables |
| **Custom** | Enter any OpenAI-compatible base URL and API key |

API keys are stored locally in `~/.markitdown-gui/settings.json` and are never committed to version control (see `.gitignore`).

---

## Plugins

MarkItDown supports third-party plugins. Plugins are **disabled by default** per MarkItDown's design — enable them in the Plugins tab.

To find available plugins, search GitHub for [#markitdown-plugin](https://github.com/topics/markitdown-plugin).

Notable plugins included in the GUI's known list:

- **markitdown-ocr** — OCR support for embedded images in PDF/DOCX/PPTX/XLSX using LLM Vision
- **pdf-to-markdown** — Enhanced PDF conversion optimized for LLM use
- **markitdown-office-extension** — Customized converters for DOCX, PPTX, XLSX, EPUB, HTML
- **markitdown-plasmate** — URL conversion via Plasmate (10-100x fewer tokens than BeautifulSoup)

---

## Project Structure

```
markitdown-gui/
├── app.py                      # Entry point
├── run.sh                      # Linux/macOS launcher
├── run.bat                     # Windows launcher
├── requirements.txt            # GUI dependencies
├── README.md                   # This file
├── .gitignore
├── src/
│   ├── __init__.py
│   ├── constants.py            # App constants, LLM providers, plugin list
│   ├── config_manager.py       # Config read/write, install helpers
│   ├── converter.py            # MarkItDown wrapper + batch converter
│   └── ui/
│       ├── __init__.py
│       ├── main_window.py      # Main window with sidebar navigation
│       ├── setup_wizard.py     # First-run installation wizard
│       ├── convert_tab.py      # Drag-and-drop conversion interface
│       ├── plugins_tab.py      # Plugin management interface
│       ├── settings_tab.py     # LLM, output, Azure, appearance settings
│       └── about_tab.py        # About screen
└── assets/
    └── (icons, images)
```

---

## Configuration File

User settings are stored at `~/.markitdown-gui/settings.json`. This file is excluded from git via `.gitignore` because it contains your API keys.

To reset all settings, delete this file and re-run the app.

---

## Contributing

Contributions are welcome. Please open an issue or pull request on GitHub.

When adding new features, keep in mind:

- This GUI is a wrapper around MarkItDown — do not fork or modify the MarkItDown source
- Follow the existing module structure (`src/ui/` for UI, `src/` for logic)
- Test on all three platforms before submitting a PR

---

## Credits

- **MarkItDown** — [Microsoft / AutoGen Team](https://github.com/microsoft/markitdown) (MIT License)
- **CustomTkinter** — [Tom Schimansky](https://github.com/TomSchimansky/CustomTkinter)
- **tkinterdnd2** — [pmgagne](https://github.com/pmgagne/tkinterdnd2)

---

## License

This GUI wrapper is released under the MIT License.

MarkItDown itself is licensed under the MIT License by Microsoft. Use of Microsoft trademarks or logos must follow [Microsoft's Trademark and Brand Guidelines](https://www.microsoft.com/en-us/legal/intellectualproperty/trademarks/usage/general).
