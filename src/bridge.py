"""Markdown Studio bridge.

Runs Microsoft MarkItDown on this computer, reports page-by-page progress, and
reads scanned PDF pages with a local OCR engine (RapidOCR or Tesseract).

Privacy: nothing is uploaded. MarkItDown runs with plugins off and without
Document Intelligence, Content Understanding or any LLM client, so no cloud
service (Microsoft or otherwise) is ever contacted.

Progress and notices go to stderr as lines starting with "@@" + JSON.
The Markdown goes to stdout as UTF-8.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

IMAGES = {".png", ".jpg", ".jpeg", ".tif", ".tiff", ".bmp", ".webp", ".gif"}
TEXT_MIN_CHARS = 25  # a page with less real text than this is treated as scanned

_last_emit = [0.0]


def emit(force=False, **kw):
    now = time.time()
    if not force and now - _last_emit[0] < 0.08:
        return
    _last_emit[0] = now
    sys.stderr.write("@@" + json.dumps(kw) + "\n")
    sys.stderr.flush()


def find_tesseract():
    t = shutil.which("tesseract")
    if t:
        return t
    for p in (
        r"C:\Program Files\Tesseract-OCR\tesseract.exe",
        r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe",
    ):
        if os.path.exists(p):
            return p
    return None


def ocr_engine_name():
    import importlib.util as u

    if u.find_spec("rapidocr") or u.find_spec("rapidocr_onnxruntime"):
        return "RapidOCR"
    if find_tesseract():
        return "Tesseract"
    return None


def probe():
    import importlib.util as u

    info = {"markitdown": None, "ocr": ocr_engine_name(), "pdfium": bool(u.find_spec("pypdfium2"))}
    try:
        import importlib.metadata as md

        info["markitdown"] = md.version("markitdown")
    except Exception:
        pass
    print(json.dumps(info))


# ---------------------------------------------------------------- OCR


def group_lines(items):
    """items: [(box(4 points), text)] -> text with lines in reading order."""
    boxes = []
    for box, text in items:
        if not text or not str(text).strip():
            continue
        try:
            ys = [float(p[1]) for p in box]
            xs = [float(p[0]) for p in box]
        except Exception:
            continue
        boxes.append((min(ys), max(ys), min(xs), str(text).strip()))
    if not boxes:
        return ""
    boxes.sort(key=lambda b: (b[0] + b[1]) / 2)
    heights = sorted(b[1] - b[0] for b in boxes)
    h = max(heights[len(heights) // 2], 1.0)
    lines = []  # [top, bottom, [(x, text)]]
    for top, bottom, x, text in boxes:
        cy = (top + bottom) / 2
        if lines and abs(cy - (lines[-1][0] + lines[-1][1]) / 2) < h * 0.55:
            ln = lines[-1]
            ln[0] = min(ln[0], top)
            ln[1] = max(ln[1], bottom)
            ln[2].append((x, text))
        else:
            lines.append([top, bottom, [(x, text)]])
    out = []
    prev_bottom = None
    for top, bottom, words in lines:
        if prev_bottom is not None and top - prev_bottom > h * 1.2:
            out.append("")
        out.append(" ".join(t for _, t in sorted(words)))
        prev_bottom = bottom
    return "\n".join(out)


class Ocr:
    def __init__(self):
        self.kind = None
        self.engine = None
        for mod in ("rapidocr", "rapidocr_onnxruntime"):
            try:
                RapidOCR = __import__(mod, fromlist=["RapidOCR"]).RapidOCR
                self.engine = RapidOCR()
                self.kind = "rapid"
                return
            except Exception:
                pass
        t = find_tesseract()
        if t:
            self.engine = t
            self.kind = "tesseract"

    def available(self):
        return self.kind is not None

    def read(self, image):
        if self.kind == "rapid":
            import numpy as np

            arr = np.array(image.convert("RGB"))[:, :, ::-1].copy()  # BGR
            res = self.engine(arr)
            items = []
            if isinstance(res, tuple):  # RapidOCR 1.x: (result, elapse)
                for row in res[0] or []:
                    items.append((row[0], row[1]))
            else:  # RapidOCR 2.x / 3.x
                boxes = getattr(res, "boxes", None)
                txts = getattr(res, "txts", None)
                if boxes is not None and txts is not None:
                    items = list(zip(boxes, txts))
            return group_lines(items)
        if self.kind == "tesseract":
            with tempfile.TemporaryDirectory() as d:
                p = os.path.join(d, "page.png")
                image.save(p)
                flags = 0x08000000 if os.name == "nt" else 0  # no console window
                out = subprocess.run([self.engine, p, "stdout"], capture_output=True, creationflags=flags)
                return out.stdout.decode("utf-8", "replace").strip()
        return ""


# ---------------------------------------------------------------- PDF helpers


class PdfPages:
    """Page count, text check and page pictures, via pypdfium2 (or PyMuPDF)."""

    def __init__(self, path):
        self.path = path
        self.kind = None
        self.doc = None
        try:
            import pypdfium2 as pdfium

            self.doc = pdfium.PdfDocument(path)
            self.kind = "pdfium"
        except Exception:
            try:
                import fitz

                self.doc = fitz.open(path)
                self.kind = "fitz"
            except Exception:
                pass

    def __len__(self):
        return len(self.doc) if self.doc is not None else 0

    def text_len(self, i):
        try:
            if self.kind == "pdfium":
                page = self.doc[i]
                tp = page.get_textpage()
                t = tp.get_text_range()
                tp.close()
                page.close()
                return len("".join(t.split()))
            if self.kind == "fitz":
                return len("".join(self.doc[i].get_text().split()))
        except Exception:
            pass
        return 10**6  # unknown: don't OCR

    def image(self, i, dpi=200):
        if self.kind == "pdfium":
            page = self.doc[i]
            img = page.render(scale=dpi / 72).to_pil()
            page.close()
            return img
        if self.kind == "fitz":
            from PIL import Image

            pix = self.doc[i].get_pixmap(dpi=dpi)
            return Image.frombytes("RGB", [pix.width, pix.height], pix.samples)
        raise RuntimeError("No PDF page renderer (pypdfium2 or PyMuPDF) is installed.")


def run_markitdown(path, keep):
    from markitdown import MarkItDown

    md = MarkItDown(enable_plugins=False)  # local converters only
    res = md.convert(path, keep_data_uris=keep)
    return getattr(res, "markdown", None) or getattr(res, "text_content", "") or ""


def convert_pdf(path, ocr_mode, keep):
    pages = PdfPages(path)
    n = len(pages)
    emit(force=True, f=0.0 if n else None, msg=f"Opening PDF ({n} pages)" if n else "Opening PDF", pages=n or None)

    targets = []
    if n and ocr_mode == "always":
        targets = list(range(n))
    elif n and ocr_mode == "auto":
        for i in range(n):
            if pages.text_len(i) < TEXT_MIN_CHARS:
                targets.append(i)
            if i % 25 == 0:
                emit(f=0.0, msg=f"Checking for scanned pages ({i + 1} of {n})", pages=n)

    ocr = None
    if targets:
        ocr = Ocr()
        if not ocr.available():
            word = "page looks" if len(targets) == 1 else "pages look"
            emit(
                force=True,
                notice=f"{len(targets)} {word} scanned (pictures of text), so no text could be read from "
                "them. Install the free OCR reader in Settings to read scanned pages on this computer.",
            )
            targets = []
            ocr = None

    full_ocr = bool(targets) and len(targets) == n
    # Work units: MarkItDown reads each page twice (layout check + text); OCR is slower per page.
    text_units = 0 if full_ocr else 2 * max(n, 1)
    ocr_units = 6 * len(targets)
    total = max(text_units + ocr_units, 1)
    state = {"p1": 0, "p2": 0}

    def report_text():
        if not n:
            done = state["p1"] + state["p2"]
            emit(f=None, msg=f"Reading page {done}")
            return
        if state["p1"] < n:
            msg = f"Reading page {min(state['p1'] + 1, n)} of {n}"
        else:
            msg = f"Extracting text, page {min(state['p2'] + 1, n)} of {n}"
        emit(f=(state["p1"] + state["p2"]) / total, msg=msg, page=state["p1"] if state["p1"] < n else state["p2"], pages=n)

    text = ""
    if not full_ocr:
        # Count pages as MarkItDown's PDF reader goes (pdfplumber pass, then pdfminer pass).
        try:
            import pdfplumber.page
            import pdfminer.pdfpage

            orig_close = pdfplumber.page.Page.close

            def close(self, *a, **k):
                state["p1"] = min(state["p1"] + 1, n or 10**9)
                report_text()
                return orig_close(self, *a, **k)

            pdfplumber.page.Page.close = close
            orig_get = pdfminer.pdfpage.PDFPage.get_pages

            def get_pages(*a, **k):
                for pg in orig_get(*a, **k):
                    yield pg
                    if not n or state["p1"] >= n:
                        state["p2"] += 1
                        report_text()

            pdfminer.pdfpage.PDFPage.get_pages = get_pages
        except Exception:
            pass
        emit(force=True, f=0.0 if n else None, msg="Reading text with MarkItDown", pages=n or None)
        text = run_markitdown(path, keep)

    if targets:
        base = text_units / total
        ocr_text = {}
        for k, i in enumerate(targets):
            emit(
                force=True,
                f=base + (6 * k) / total,
                msg=f"Reading scanned page {k + 1} of {len(targets)} with OCR",
                page=i + 1,
                pages=n,
            )
            try:
                ocr_text[i] = ocr.read(pages.image(i))
            except Exception as e:  # keep going with the other pages
                ocr_text[i] = ""
                emit(force=True, notice=f"OCR couldn't read page {i + 1}: {e}")
        if full_ocr:
            text = "".join(ocr_text[i].strip() + "\n\n\f" for i in range(n))
        else:
            parts = text.split("\f")
            if len(parts) >= n:
                for i, t in ocr_text.items():
                    if t.strip():
                        parts[i] = (parts[i].strip() + "\n\n" if parts[i].strip() else "") + t.strip() + "\n\n"
                text = "\f".join(parts)
            else:
                extra = [ocr_text[i].strip() for i in targets if ocr_text[i].strip()]
                if extra:
                    text = text.rstrip() + "\n\n\f" + "\n\n\f".join(extra) + "\n"
        engine = "RapidOCR" if ocr.kind == "rapid" else "Tesseract"
        emit(force=True, notice=f"Read {len(targets)} scanned page(s) with {engine} on this computer.")

    emit(force=True, f=1.0, msg="Finishing")
    return text


def convert_image(path, ocr_mode, keep):
    if ocr_mode != "off":
        ocr = Ocr()
        if ocr.available():
            from PIL import Image

            emit(force=True, f=None, msg="Reading the picture with OCR")
            return ocr.read(Image.open(path))
        emit(force=True, notice="Install the free OCR reader in Settings to read text in pictures.")
    return run_markitdown(path, keep)


def main():
    args = sys.argv[1:]
    if not args:
        print("usage: bridge.py FILE [--ocr off|auto|always] [--keep-data-uris] | --probe")
        return 2
    if args[0] == "--probe":
        probe()
        return 0
    path = args[0]
    ocr_mode = "auto"
    keep = False
    i = 1
    while i < len(args):
        if args[i] == "--ocr" and i + 1 < len(args):
            ocr_mode = args[i + 1]
            i += 1
        elif args[i] == "--keep-data-uris":
            keep = True
        i += 1
    ext = os.path.splitext(path)[1].lower()
    emit(force=True, f=None, msg="Starting MarkItDown")
    if ext == ".pdf":
        text = convert_pdf(path, ocr_mode, keep)
    elif ext in IMAGES:
        text = convert_image(path, ocr_mode, keep)
    else:
        emit(force=True, f=None, msg="Converting with MarkItDown")
        text = run_markitdown(path, keep)
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stdout.write(text)
    sys.stdout.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
