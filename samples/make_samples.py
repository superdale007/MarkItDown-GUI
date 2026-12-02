"""Makes small sample documents (PDF + DOCX) with headers, footers and page numbers
so the cleanup tool can be tried out. Run: python make_samples.py"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def make_pdf(path, pages):
    objs = []

    def add(s):
        objs.append(s)
        return len(objs)

    font = add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    pages_id_placeholder = len(objs) + 1
    add("PAGES")
    kids = []
    for i, lines in enumerate(pages, 1):
        y = 800
        parts = ["BT /F1 11 Tf"]
        for text, yy in lines:
            esc = text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
            parts.append(f"1 0 0 1 60 {yy} Tm ({esc}) Tj")
        parts.append("ET")
        stream = "\n".join(parts)
        content = add(f"<< /Length {len(stream)} >>\nstream\n{stream}\nendstream")
        page = add(
            f"<< /Type /Page /Parent {pages_id_placeholder} 0 R /MediaBox [0 0 595 842] "
            f"/Contents {content} 0 R /Resources << /Font << /F1 {font} 0 R >> >> >>"
        )
        kids.append(page)
    objs[pages_id_placeholder - 1] = (
        f"<< /Type /Pages /Kids [{' '.join(f'{k} 0 R' for k in kids)}] /Count {len(kids)} >>"
    )
    catalog = add(f"<< /Type /Catalog /Pages {pages_id_placeholder} 0 R >>")
    out = "%PDF-1.4\n"
    offsets = []
    for n, o in enumerate(objs, 1):
        offsets.append(len(out.encode("latin-1")))
        out += f"{n} 0 obj\n{o}\nendobj\n"
    xref = len(out.encode("latin-1"))
    out += f"xref\n0 {len(objs)+1}\n0000000000 65535 f \n"
    for off in offsets:
        out += f"{off:010d} 00000 n \n"
    out += f"trailer\n<< /Size {len(objs)+1} /Root {catalog} 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    with open(path, "wb") as f:
        f.write(out.encode("latin-1"))


body = [
    "The quarterly review covers progress across all teams. Revenue grew in every",
    "region, with the strongest gains in the northern markets. Hiring kept pace with",
    "demand and customer satisfaction scores improved for the third straight quarter.",
    "",
    "Key priorities for the next period include improving onboarding, reducing",
    "support response times, and launching the new reporting dashboard.",
]
bodies = [
    body,
    [
        "Customer onboarding now takes four days instead of nine. The support team",
        "answered most tickets within a working day, and the new help centre cut",
        "repeat questions by a third.",
        "",
        "Next quarter the team will add guided setup for larger accounts.",
    ],
    [
        "Supplier costs remain the largest risk. The team will review contracts and",
        "look for a second supplier before the end of next quarter.",
        "",
        "The annual plan will be published once the budget is approved.",
    ],
]
pages = []
total = 3
for p in range(1, total + 1):
    lines = [("ACME Corp - Confidential", 810), (f"Section {p}: Highlights", 760)]
    y = 730
    for b in bodies[p - 1]:
        if b:
            lines.append((b, y))
        y -= 16
    lines.append((f"Page {p} of {total}", 40))
    lines.append(("Quarterly Report 2026", 25))
    pages.append(lines)
make_pdf(os.path.join(HERE, "sample-report.pdf"), pages)

try:
    import docx

    d = docx.Document()
    sec = d.sections[0]
    sec.header.paragraphs[0].text = "Internal Memo - Do Not Distribute"
    sec.footer.paragraphs[0].text = "Page 1"
    d.add_heading("Team Update", 1)
    d.add_paragraph("This memo summarises the decisions from the planning meeting.")
    d.add_paragraph("Ship the beta by the end of the month", style="List Bullet")
    d.add_paragraph("Collect feedback from ten pilot customers", style="List Bullet")
    d.add_heading("Next steps", 2)
    d.add_paragraph("Each lead will share a short plan by Friday.")
    d.save(os.path.join(HERE, "sample-memo.docx"))
except ImportError:
    pass

print("samples written")

# A "scanned" copy: every page is only a picture, with no text layer.
try:
    import pypdfium2 as pdfium

    src = pdfium.PdfDocument(os.path.join(HERE, "sample-report.pdf"))
    import io
    import fitz

    out = fitz.open()
    for i in range(len(src)):
        buf = io.BytesIO()
        src[i].render(scale=2).to_pil().convert("RGB").save(buf, format="PNG")
        page = out.new_page(width=595, height=842)
        page.insert_image(page.rect, stream=buf.getvalue())
    out.save(os.path.join(HERE, "sample-scanned.pdf"))
except Exception as e:
    print("no scanned sample:", e)
