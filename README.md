# Markdown Studio

**Messy documents in, clean Markdown out.**

Markdown Studio turns Word, PDF, PowerPoint, Excel, HTML and text files into clean Markdown. Microsoft's free [MarkItDown](https://github.com/microsoft/markitdown) does the converting, and a built-in cleanup tool strips out the junk that usually comes along for the ride: running headers and footers, page numbers, broken lines, split words and more.

Perfect for feeding documents to AI tools, building notes, or just getting readable text out of a stubborn PDF. Everything happens on your computer.

![Markdown Studio](docs/screenshot.png)

## What it does

- **Drop in files or whole folders:** PDF, DOCX, PPTX, XLSX, HTML, CSV, EPUB, TXT, Markdown and pictures.
- **Cleanup tool** that runs after conversion, with changes you see instantly: headers and footers, page numbers, repeated lines, contents dot leaders, images, broken lines, split words, bullets, capital-letter headings, extra blank lines, plus your own "remove lines containing..." rules.
- **Presets** (Off, Gentle, Standard, Thorough) and a **Removed** list with a Keep button for every line, so nothing disappears without you knowing.
- **Preview, Markdown and "Before cleanup" views**, fast even for very long documents.
- **Progress bar** with the current page, time left and a Cancel button.
- **OCR for scanned PDFs** with free, open-source RapidOCR (or Tesseract), running on your computer.
- **Save** next to the originals or into one folder, copy to the clipboard, and pick light or dark.
- **Updates itself:** shows a pop-up when a new version is ready and installs it after checking its fingerprint.
- **Add to the Start menu** (Applications folder on Mac, app menu on Linux) so search finds it.
- Runs on **Windows, macOS and Linux**.

| | |
|---|---|
| ![Light look](docs/screenshots/light.png) | ![Settings](docs/screenshots/settings.png) |

## Download

Grab the file for your computer from the [Releases](../../releases/latest) page.

| Your computer | File |
|---|---|
| Windows 10 / 11 | `markdown-studio-windows-x86_64.exe` |
| Mac (Intel or Apple silicon) | `markdown-studio-macos-universal` |
| Linux (64-bit PC) | `markdown-studio-linux-x86_64` |

Put it in a folder of your own (for example Documents) before you run it. The app then offers to add itself to the Start menu, and new versions arrive by themselves.

**You'll also need MarkItDown.** Markdown Studio uses Python with MarkItDown installed to do the converting (plain-text and Markdown files work without it). In a terminal, run:

```
pip install "markitdown[all]"
```

For scanned PDFs, open **Settings → Install free OCR reader** (or run `pip install rapidocr onnxruntime`).

**Seeing a security warning the first time?** Markdown Studio isn't code-signed yet.
- **Windows:** "Windows protected your PC" → click **More info**, then **Run anyway**.
- **Mac:** right-click the file and choose **Open**.
- **Mac and Linux:** you may also need to run `chmod +x markdown-studio-*` in Terminal.

## Privacy

Everything happens on your computer. Your documents are never uploaded: MarkItDown runs with its cloud services (Azure Document Intelligence, Content Understanding) and AI plugins switched off, and OCR runs locally. The app only goes online to check GitHub for a new version (you can turn this off in Settings) and when you click a link such as the support buttons.

## Found a bug or have an idea?

[Open an issue](../../issues/new/choose). For security problems, please [report privately](SECURITY.md) instead.

## Building from source

Install [Rust](https://rustup.rs), then in this folder:

```
cargo build --release
```

The program is `target/release/markdown_studio` (`.exe` on Windows). On Linux you need the usual window libraries first (see `.github/workflows/release.yml` for the list).

`samples/make_samples.py` makes small test documents (a PDF with headers and footers, a Word memo and a scanned PDF). `samples/make_big.py` makes a 400-page PDF for trying the progress bar.

A note on `vendor/windows-link`, `build.rs` and `.cargo/config.toml`: these let the app build with the Windows GNU Rust toolchain when no MinGW tools are installed. They change nothing on macOS, Linux or the standard Windows (MSVC) toolchain.

Maintainers: see [PUBLISHING.md](PUBLISHING.md) for how releases are built and published.

## About the old MarkItDown GUI

This repository used to hold **MarkItDown GUI**, an earlier Python version. Markdown Studio replaces it starting with version 2.0.0. The old version is still available from the [v1.0.0 release](../../releases/tag/v1.0.0).

## License

MIT. See [LICENSE](LICENSE).

## Support

Markdown Studio is made by **DDID: [DaleDumbsITDown.com](https://daledumbsitdown.com)**. If it saves you time, you can buy me a coffee (or a Red Bull) on [Ko-fi](https://ko-fi.com/superdale) or via [PayPal @dalemeredith](https://paypal.me/dalemeredith).
