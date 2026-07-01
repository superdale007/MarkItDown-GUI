"""
MarkItDown GUI — Markdown Cleaner
Post-processing pipeline that cleans up Markdown output from MarkItDown.

Inspired by pdf2md.morethan.io's approach of detecting and removing
repetitive content (headers/footers/page numbers) that appears on every page.
"""

import re
from collections import Counter
from typing import Optional


# ─── Individual Cleanup Functions ────────────────────────────────────────────

def remove_page_numbers(text: str) -> str:
    """
    Remove standalone page number lines.
    Matches patterns like: '1', 'Page 1', 'Page 1 of 10', '- 1 -', '1 / 10'
    """
    patterns = [
        r"^\s*[-–—]?\s*\d+\s*[-–—]?\s*$",          # - 1 - or just 1
        r"^\s*[Pp]age\s+\d+(\s+of\s+\d+)?\s*$",     # Page 1 or Page 1 of 10
        r"^\s*\d+\s*/\s*\d+\s*$",                    # 1 / 10
        r"^\s*\d+\s*\|\s*\d+\s*$",                   # 1 | 10
    ]
    combined = re.compile("|".join(f"({p})" for p in patterns), re.MULTILINE)
    return combined.sub("", text)


def remove_repeated_lines(text: str, threshold: int = 3) -> str:
    """
    Detect lines that appear 3+ times across the document and remove them.
    This catches repetitive headers, footers, watermarks, and boilerplate
    (e.g. 'Confidential', 'All rights reserved', document titles on every page).

    threshold: minimum number of occurrences to consider a line repetitive.
    """
    lines = text.split("\n")
    # Count non-empty, non-heading lines
    line_counts = Counter(
        line.strip() for line in lines
        if line.strip() and not line.strip().startswith("#")
    )
    repeated = {line for line, count in line_counts.items() if count >= threshold}
    if not repeated:
        return text

    cleaned = []
    for line in lines:
        if line.strip() in repeated:
            continue
        cleaned.append(line)
    return "\n".join(cleaned)


def remove_horizontal_rules(text: str) -> str:
    """
    Remove excessive horizontal rules (--- or *** or ___).
    Keeps the first one in a sequence but removes consecutive duplicates.
    """
    # Replace 3+ consecutive HR lines with a single one
    text = re.sub(r"(\n[-*_]{3,}\n){2,}", "\n---\n", text)
    return text


def fix_broken_lines(text: str) -> str:
    """
    Merge lines that were broken mid-sentence (common in PDF extraction).
    A line is considered broken if it ends without sentence-ending punctuation
    and the next line starts with a lowercase letter.
    Does NOT merge lines that are headings, list items, or blank.
    """
    lines = text.split("\n")
    result = []
    i = 0
    while i < len(lines):
        line = lines[i]
        # Check if this line should be merged with the next
        if (
            i + 1 < len(lines)
            and line.strip()
            and not line.strip().startswith(("#", "-", "*", ">", "|", "!"))
            and not re.search(r"[.!?:]\s*$", line.rstrip())
            and lines[i + 1].strip()
            and re.match(r"^[a-z]", lines[i + 1].strip())
        ):
            result.append(line.rstrip() + " " + lines[i + 1].lstrip())
            i += 2
        else:
            result.append(line)
            i += 1
    return "\n".join(result)


def collapse_blank_lines(text: str) -> str:
    """
    Collapse 3+ consecutive blank lines into a maximum of 2.
    Keeps paragraph spacing but removes excessive whitespace gaps.
    """
    return re.sub(r"\n{4,}", "\n\n\n", text)


def remove_hyphenation(text: str) -> str:
    """
    Rejoin words that were hyphenated across line breaks in PDF extraction.
    e.g. 'cyber-\nsecurity' → 'cybersecurity'
    """
    return re.sub(r"(\w)-\n(\w)", r"\1\2", text)


def clean_table_formatting(text: str) -> str:
    """
    Fix common table formatting issues from PDF extraction:
    - Remove lines that are just pipes with no content
    - Normalize spacing around pipe characters
    """
    lines = text.split("\n")
    cleaned = []
    for line in lines:
        # Skip lines that are just pipes and spaces (malformed table rows)
        if re.match(r"^\s*\|[\s|]+\|\s*$", line) and not re.search(r"\w", line):
            continue
        cleaned.append(line)
    return "\n".join(cleaned)


def remove_header_footer_blocks(text: str, threshold: int = 3) -> str:
    """
    Detect and remove blocks of 1-3 lines that repeat near page boundaries.
    This is the key feature from pdf2md — it identifies content that appears
    on every page (like 'Company Name | Confidential | Page X') and strips it.

    Strategy: look for short line groups that appear threshold+ times.
    """
    lines = text.split("\n")
    # Build n-grams of 1, 2, and 3 consecutive non-empty lines
    block_counts: Counter = Counter()
    for size in (1, 2, 3):
        for i in range(len(lines) - size + 1):
            block = tuple(l.strip() for l in lines[i:i+size]
                         if l.strip() and not l.strip().startswith("#"))
            if len(block) == size and all(b for b in block):
                block_counts[block] += 1

    # Find blocks that repeat enough to be headers/footers
    repeated_blocks: set[tuple] = set()
    for block, count in block_counts.items():
        if count >= threshold:
            # Only remove short blocks (not real content paragraphs)
            total_chars = sum(len(b) for b in block)
            if total_chars < 200:
                repeated_blocks.add(block)

    if not repeated_blocks:
        return text

    # Build a set of individual lines that are part of repeated blocks
    repeated_lines: set[str] = set()
    for block in repeated_blocks:
        for line in block:
            repeated_lines.add(line)

    cleaned = []
    for line in lines:
        if line.strip() in repeated_lines:
            continue
        cleaned.append(line)
    return "\n".join(cleaned)


def strip_leading_trailing_whitespace(text: str) -> str:
    """Strip leading/trailing whitespace from the whole document."""
    return text.strip() + "\n"


# ─── Cleanup Pipeline ─────────────────────────────────────────────────────────

DEFAULT_OPTIONS = {
    "remove_page_numbers":       True,
    "remove_repeated_lines":     True,
    "remove_header_footer":      True,
    "fix_broken_lines":          False,   # Off by default — can merge intentional breaks
    "remove_hyphenation":        True,
    "collapse_blank_lines":      True,
    "remove_horizontal_rules":   False,   # Off by default — may be intentional
    "clean_table_formatting":    True,
    "strip_whitespace":          True,
    "repeat_threshold":          3,       # How many times = "repetitive"
}


def clean_markdown(text: str, options: Optional[dict] = None) -> str:
    """
    Run the full cleanup pipeline on Markdown text.
    Pass an options dict to override any DEFAULT_OPTIONS.
    Returns cleaned Markdown string.
    """
    opts = {**DEFAULT_OPTIONS, **(options or {})}
    threshold = int(opts.get("repeat_threshold", 3))

    if opts.get("remove_header_footer"):
        text = remove_header_footer_blocks(text, threshold=threshold)

    if opts.get("remove_repeated_lines"):
        text = remove_repeated_lines(text, threshold=threshold)

    if opts.get("remove_page_numbers"):
        text = remove_page_numbers(text)

    if opts.get("remove_hyphenation"):
        text = remove_hyphenation(text)

    if opts.get("fix_broken_lines"):
        text = fix_broken_lines(text)

    if opts.get("clean_table_formatting"):
        text = clean_table_formatting(text)

    if opts.get("remove_horizontal_rules"):
        text = remove_horizontal_rules(text)

    if opts.get("collapse_blank_lines"):
        text = collapse_blank_lines(text)

    if opts.get("strip_whitespace"):
        text = strip_leading_trailing_whitespace(text)

    return text
