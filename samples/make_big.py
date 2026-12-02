"""Makes a 400-page PDF (big-report.pdf) for trying the progress bar."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_samples import make_pdf, HERE

pages = []
for p in range(1, 401):
    lines = [("ACME Corp - Confidential", 810), (f"Chapter {p}", 760)]
    y = 730
    for k in range(40):
        lines.append((f"Line {k} of page {p}: the quarterly figures show steady progress in every region.", y))
        y -= 16
    lines.append((f"Page {p} of 400", 40))
    pages.append(lines)
make_pdf(os.path.join(HERE, "big-report.pdf"), pages)
print("big-report.pdf written")
