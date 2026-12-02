//! The "cleanup" post-process: takes the Markdown that MarkItDown produced and
//! removes noise such as running headers/footers, page numbers and leftovers of
//! the page layout. Everything is line based so every removed line can be shown
//! (and restored) in the Changes view.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanOptions {
    pub enabled: bool,
    // Remove noise
    pub headers_footers: bool,
    pub page_numbers: bool,
    pub repeated_lines: bool,
    pub min_repeats: usize,
    pub toc_leaders: bool,
    pub images: bool,
    // Tidy text
    pub join_lines: bool,
    pub fix_hyphenation: bool,
    pub bullets: bool,
    pub caps_headings: bool,
    pub collapse_blank: bool,
    pub trim_spaces: bool,
    pub page_dividers: bool,
    // Custom removal, one rule per line: plain text (line contains) or /regex/
    pub custom_rules: String,
}

impl Default for CleanOptions {
    fn default() -> Self {
        Self::preset(Preset::Standard)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Off,
    Gentle,
    Standard,
    Thorough,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Off, Preset::Gentle, Preset::Standard, Preset::Thorough];
    pub fn label(self) -> &'static str {
        match self {
            Preset::Off => "Off",
            Preset::Gentle => "Gentle",
            Preset::Standard => "Standard",
            Preset::Thorough => "Thorough",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Preset::Off => "Keep MarkItDown's output exactly as it is",
            Preset::Gentle => "Page numbers, page breaks and spacing only",
            Preset::Standard => "Headers, footers, page numbers and broken lines",
            Preset::Thorough => "Everything, including images and contents leaders",
        }
    }
}

impl CleanOptions {
    pub fn preset(p: Preset) -> Self {
        let mut o = CleanOptions {
            enabled: true,
            headers_footers: true,
            page_numbers: true,
            repeated_lines: true,
            min_repeats: 3,
            toc_leaders: false,
            images: false,
            join_lines: true,
            fix_hyphenation: true,
            bullets: true,
            caps_headings: false,
            collapse_blank: true,
            trim_spaces: true,
            page_dividers: false,
            custom_rules: String::new(),
        };
        match p {
            Preset::Off => o.enabled = false,
            Preset::Gentle => {
                o.headers_footers = false;
                o.repeated_lines = false;
                o.join_lines = false;
                o.fix_hyphenation = false;
                o.bullets = false;
            }
            Preset::Standard => {}
            Preset::Thorough => {
                o.toc_leaders = true;
                o.images = true;
                o.caps_headings = true;
                o.min_repeats = 2;
            }
        }
        o
    }

    /// Which preset these options match, ignoring the custom rules.
    pub fn matching_preset(&self) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| {
            let mut a = CleanOptions::preset(*p);
            a.custom_rules = self.custom_rules.clone();
            if !self.enabled && !a.enabled {
                return true;
            }
            &a == self
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    HeaderFooter,
    PageNumber,
    Repeated,
    TocLeader,
    Image,
    Custom,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Reason::HeaderFooter => "Header / footer",
            Reason::PageNumber => "Page number",
            Reason::Repeated => "Repeated line",
            Reason::TocLeader => "Contents leader",
            Reason::Image => "Image",
            Reason::Custom => "Custom rule",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Removed {
    pub text: String,
    pub reason: Reason,
    pub page: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct CleanReport {
    pub removed: Vec<Removed>,
    pub pages: usize,
    pub joined_lines: usize,
    pub hyphens_fixed: usize,
    pub bullets_fixed: usize,
    pub headings_made: usize,
    pub blank_collapsed: usize,
    pub bad_rules: Vec<String>,
}

impl CleanReport {
    pub fn count(&self, r: Reason) -> usize {
        self.removed.iter().filter(|x| x.reason == r).count()
    }
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

fn page_number_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?ix)^(
            (page|pg\.?|p\.|seite|página|pagina)\s*\d{1,4}(\s*(of|/|de|von)\s*\d{1,4})? |
            \d{1,4}\s*(of|/)\s*\d{1,4} |
            [-–—~]\s*\d{1,4}\s*[-–—~] |
            \[\s*\d{1,4}\s*\] |
            \(\s*\d{1,4}\s*\) |
            \d{1,4}
        )$",
    )
}

fn roman_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^[ivxlc]{1,6}$")
}

fn toc_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^.{2,}?(\.{4,}|…{2,}|(\s?\.\s){3,}|_{4,})\s*[\divxlcIVXLC]{1,6}\s*$")
}

fn image_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"!\[[^\]]*\]\([^)]*\)")
}

fn bullet_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^(\s*)[•●▪◦‣∙·○■□➢►▸◆◇❖✓✔→]\s*")
}

fn key_digits_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\d+")
}

/// A normalised key for comparing header/footer lines across pages:
/// page numbers vary, so digits become `#`.
fn line_key(s: &str) -> String {
    let t = s.trim().trim_start_matches('#').trim().to_lowercase();
    let t = key_digits_re().replace_all(&t, "#");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn exact_key(s: &str) -> String {
    let t = s.trim().trim_start_matches('#').trim().to_lowercase();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_page_number(s: &str) -> bool {
    let t = s.trim().trim_matches('*').trim();
    !t.is_empty() && (page_number_re().is_match(t) || roman_re().is_match(t))
}

fn is_structural(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('#')
        || t.starts_with('|')
        || t.starts_with('>')
        || t.starts_with("```")
        || t.starts_with("~~~")
        || t.starts_with('<')
        || t.starts_with("- ")
        || t.starts_with("* ")
        || t.starts_with("+ ")
        || line.starts_with("    ")
        || line.starts_with('\t')
        || is_rule(t)
        || ordered_item(t)
}

fn is_rule(t: &str) -> bool {
    let t = t.trim();
    t.len() >= 3
        && (t.chars().all(|c| c == '-' || c == ' ')
            || t.chars().all(|c| c == '*' || c == ' ')
            || t.chars().all(|c| c == '_' || c == ' '))
}

fn ordered_item(t: &str) -> bool {
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 3 {
        return false;
    }
    let rest = &t[digits.len()..];
    rest.starts_with(". ") || rest.starts_with(") ")
}

struct Rule {
    text: String,
    regex: Option<Regex>,
}

fn parse_rules(src: &str, bad: &mut Vec<String>) -> Vec<Rule> {
    let mut out = Vec::new();
    for raw in src.lines() {
        let r = raw.trim();
        if r.is_empty() {
            continue;
        }
        if r.len() >= 2 && r.starts_with('/') && r.ends_with('/') {
            let pat = &r[1..r.len() - 1];
            match Regex::new(&format!("(?i){pat}")) {
                Ok(rx) => out.push(Rule { text: r.to_string(), regex: Some(rx) }),
                Err(_) => bad.push(r.to_string()),
            }
        } else {
            out.push(Rule { text: r.to_lowercase(), regex: None });
        }
    }
    out
}

fn rule_matches(rules: &[Rule], line: &str) -> bool {
    let lower = line.to_lowercase();
    rules.iter().any(|r| match &r.regex {
        Some(rx) => rx.is_match(line),
        None => lower.contains(&r.text),
    })
}

/// Clean `input`. Lines whose trimmed text is in `keep` are never removed.
pub fn clean(input: &str, o: &CleanOptions, keep: &HashSet<String>) -> (String, CleanReport) {
    let mut report = CleanReport::default();
    let text = input.replace("\r\n", "\n").replace('\r', "\n");
    let page_texts: Vec<&str> = text.split('\u{c}').collect();
    // A trailing form feed leaves an empty last page.
    let page_texts: Vec<&str> = {
        let mut p = page_texts;
        while p.len() > 1 && p.last().is_some_and(|s| s.trim().is_empty()) {
            p.pop();
        }
        p
    };
    report.pages = page_texts.len();

    if !o.enabled {
        let mut out = page_texts.join("\n\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        return (out, report);
    }

    let rules = parse_rules(&o.custom_rules, &mut report.bad_rules);
    let paged = page_texts.len() >= 2;
    let mut pages: Vec<Vec<Option<String>>> = page_texts
        .iter()
        .map(|p| p.split('\n').map(|l| Some(l.to_string())).collect())
        .collect();

    // Index of the first/last few non-empty lines of each page: the "edge zones"
    // where running headers, footers and page numbers live.
    const EDGE: usize = 3;
    let edge_zone = |page: &Vec<Option<String>>| -> Vec<usize> {
        let idx: Vec<usize> = page
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_deref().is_some_and(|s| !s.trim().is_empty()))
            .map(|(i, _)| i)
            .collect();
        let mut z: Vec<usize> = idx.iter().take(EDGE).copied().collect();
        z.extend(idx.iter().rev().take(EDGE).copied());
        z.sort_unstable();
        z.dedup();
        z
    };

    fn take(
        report: &mut CleanReport,
        pages: &mut [Vec<Option<String>>],
        paged: bool,
        p: usize,
        i: usize,
        reason: Reason,
    ) {
        if let Some(line) = pages[p][i].take() {
            report.removed.push(Removed {
                text: line.trim().to_string(),
                reason,
                page: if paged { Some(p + 1) } else { None },
            });
        }
    }
    macro_rules! remove {
        ($pages:expr, $p:expr, $i:expr, $reason:expr) => {
            take(&mut report, &mut $pages, paged, $p, $i, $reason)
        };
    }
    let kept = |l: &str| keep.contains(l.trim());

    // 1. Running headers and footers (documents with page breaks).
    if o.headers_footers && paged {
        // Exact repeats (same text) need half the pages; lines whose numbers
        // change from page to page ("Report 2026 - 7") need nearly every page,
        // so numbered body headings like "Section 1" / "Section 2" survive.
        let mut exact: HashMap<String, HashSet<usize>> = HashMap::new();
        let mut fuzzy: HashMap<String, HashSet<usize>> = HashMap::new();
        for (p, page) in pages.iter().enumerate() {
            for i in edge_zone(page) {
                let l = page[i].as_deref().unwrap_or("");
                let k = line_key(l);
                // Running headers are short; long sentence-like lines are body text.
                let sentence = l.trim().chars().count() > 60 && ends_sentence(l);
                if k.len() >= 2 && k.chars().count() <= 90 && !sentence && k.chars().any(|c| c.is_alphanumeric()) {
                    fuzzy.entry(k).or_default().insert(p);
                    exact.entry(exact_key(l)).or_default().insert(p);
                }
            }
        }
        let n = pages.len() as f32;
        let need_exact = (n * 0.5).ceil().max(2.0) as usize;
        let need_fuzzy = (n * 0.8).ceil().max(3.0) as usize;
        let noisy_exact: HashSet<String> =
            exact.into_iter().filter(|(_, s)| s.len() >= need_exact).map(|(k, _)| k).collect();
        let noisy_fuzzy: HashSet<String> =
            fuzzy.into_iter().filter(|(_, s)| s.len() >= need_fuzzy).map(|(k, _)| k).collect();
        for p in 0..pages.len() {
            for i in edge_zone(&pages[p]) {
                let l = pages[p][i].clone().unwrap_or_default();
                let noisy = noisy_exact.contains(&exact_key(&l)) || noisy_fuzzy.contains(&line_key(&l));
                if !kept(&l) && noisy {
                    let reason =
                        if is_page_number(&l) { Reason::PageNumber } else { Reason::HeaderFooter };
                    remove!(pages, p, i, reason);
                }
            }
        }
    }

    // 2. Page numbers.
    if o.page_numbers {
        for p in 0..pages.len() {
            let candidates: Vec<usize> = if paged {
                edge_zone(&pages[p])
            } else {
                (0..pages[p].len()).collect()
            };
            for i in candidates {
                let Some(l) = pages[p][i].clone() else { continue };
                if kept(&l) || !is_page_number(&l) {
                    continue;
                }
                let t = l.trim();
                let worded = t.chars().any(|c| c.is_alphabetic()) && !roman_re().is_match(t);
                // Without page breaks, a bare number is only a page number when it
                // stands alone between blank lines (otherwise it may be table data).
                let alone = {
                    let blank = |j: Option<usize>| {
                        j.and_then(|j| pages[p].get(j))
                            .map(|x| x.as_deref().is_none_or(|s| s.trim().is_empty()))
                            .unwrap_or(true)
                    };
                    blank(i.checked_sub(1)) && blank(Some(i + 1))
                };
                if paged || worded || alone {
                    remove!(pages, p, i, Reason::PageNumber);
                }
            }
        }
    }

    // 3. Short lines repeated many times (catches headers in files without page breaks).
    if o.repeated_lines {
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut in_code = false;
        for page in &pages {
            for l in page.iter().flatten() {
                let t = l.trim();
                if t.starts_with("```") {
                    in_code = !in_code;
                }
                if in_code || t.is_empty() || t.len() > 90 || is_structural(l) {
                    continue;
                }
                *counts.entry(line_key(t)).or_default() += 1;
            }
        }
        let min = o.min_repeats.max(2);
        let mut in_code = false;
        for p in 0..pages.len() {
            for i in 0..pages[p].len() {
                let Some(l) = pages[p][i].clone() else { continue };
                let t = l.trim();
                if t.starts_with("```") {
                    in_code = !in_code;
                }
                if in_code || t.is_empty() || t.len() > 90 || is_structural(&l) || kept(&l) {
                    continue;
                }
                let k = line_key(t);
                if k.chars().filter(|c| c.is_alphabetic()).count() >= 3
                    && counts.get(&k).copied().unwrap_or(0) >= min
                {
                    remove!(pages, p, i, Reason::Repeated);
                }
            }
        }
    }

    // 4. Contents dot leaders, images and custom rules.
    for p in 0..pages.len() {
        for i in 0..pages[p].len() {
            let Some(l) = pages[p][i].clone() else { continue };
            if l.trim().is_empty() || kept(&l) {
                continue;
            }
            if o.toc_leaders && toc_re().is_match(l.trim()) {
                remove!(pages, p, i, Reason::TocLeader);
            } else if !rules.is_empty() && rule_matches(&rules, &l) {
                remove!(pages, p, i, Reason::Custom);
            } else if o.images && image_re().is_match(&l) {
                let stripped = image_re().replace_all(&l, "").to_string();
                if stripped.trim().is_empty() {
                    remove!(pages, p, i, Reason::Image);
                } else {
                    for m in image_re().find_iter(&l) {
                        report.removed.push(Removed {
                            text: m.as_str().to_string(),
                            reason: Reason::Image,
                            page: if paged { Some(p + 1) } else { None },
                        });
                    }
                    pages[p][i] = Some(stripped);
                }
            }
        }
    }

    // Re-assemble pages. A removed line leaves no trace; pages join with a blank line
    // (or a divider).
    let mut lines: Vec<String> = Vec::new();
    for (p, page) in pages.into_iter().enumerate() {
        if p > 0 {
            lines.push(String::new());
            if o.page_dividers {
                lines.push("---".into());
                lines.push(String::new());
            }
        }
        lines.extend(page.into_iter().flatten());
    }

    // 5. Tidy text.
    if o.trim_spaces {
        for l in lines.iter_mut() {
            let t = l.trim_end().to_string();
            *l = t;
        }
    }
    if o.bullets {
        for l in lines.iter_mut() {
            if bullet_re().is_match(l) {
                *l = bullet_re().replace(l, "${1}- ").to_string();
                report.bullets_fixed += 1;
            }
        }
    }
    if o.caps_headings {
        let n = lines.len();
        for i in 0..n {
            let t = lines[i].trim();
            let letters = t.chars().filter(|c| c.is_alphabetic()).count();
            let blank_before = i == 0 || lines[i - 1].trim().is_empty();
            let blank_after = i + 1 >= n || lines[i + 1].trim().is_empty();
            if letters >= 3
                && t.len() <= 70
                && !t.chars().any(|c| c.is_lowercase())
                && !t.ends_with(['.', ',', ';'])
                && !is_structural(&lines[i])
                && blank_before
                && blank_after
            {
                lines[i] = format!("## {t}");
                report.headings_made += 1;
            }
        }
    }
    if o.fix_hyphenation || o.join_lines {
        lines = join_paragraph_lines(lines, o, &mut report);
    }
    if o.collapse_blank {
        let mut out: Vec<String> = Vec::with_capacity(lines.len());
        let mut in_code = false;
        for l in lines {
            if l.trim_start().starts_with("```") {
                in_code = !in_code;
            }
            let blank = l.trim().is_empty();
            if blank && !in_code && out.last().is_none_or(|p: &String| p.trim().is_empty()) {
                report.blank_collapsed += 1;
                continue;
            }
            out.push(if blank && !in_code { String::new() } else { l });
        }
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
            report.blank_collapsed += 1;
        }
        lines = out;
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    (out, report)
}

fn ends_sentence(s: &str) -> bool {
    s.trim_end().ends_with(['.', '!', '?', ':', ';', '"', '”'])
}

/// Join hard-wrapped lines into paragraphs and repair words split by a hyphen
/// at the end of a line. Markdown structure (headings, lists, tables, code) is
/// left alone.
fn join_paragraph_lines(lines: Vec<String>, o: &CleanOptions, r: &mut CleanReport) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut in_code = false;
    let mut can_join_prev = false;
    for l in lines {
        let t = l.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            out.push(l);
            can_join_prev = false;
            continue;
        }
        if in_code || t.is_empty() || is_structural(&l) {
            can_join_prev = !in_code && !t.is_empty() && is_list_item(&l);
            out.push(l);
            continue;
        }
        // Contents entries ("Highlights ..... 2") stay on their own lines.
        if toc_re().is_match(t) {
            out.push(l);
            can_join_prev = false;
            continue;
        }
        if can_join_prev {
            let prev = out.last_mut().expect("previous line");
            let pt = prev.trim_end();
            let hyphen_split = pt.len() > 2
                && pt.ends_with('-')
                && !pt.ends_with("--")
                && pt.chars().rev().nth(1).is_some_and(|c| c.is_alphabetic())
                && t.chars().next().is_some_and(|c| c.is_lowercase());
            if o.fix_hyphenation && hyphen_split {
                let mut joined = pt[..pt.len() - 1].to_string();
                joined.push_str(t);
                *prev = joined;
                r.hyphens_fixed += 1;
                continue;
            }
            let long = pt.chars().count() >= 55;
            if o.join_lines && (!ends_sentence(pt) || long) && !prev.ends_with("  ") {
                let joined = format!("{} {}", pt, t);
                *prev = joined;
                r.joined_lines += 1;
                continue;
            }
        }
        out.push(l);
        can_join_prev = true;
    }
    out
}

fn is_list_item(l: &str) -> bool {
    let t = l.trim_start();
    t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") || ordered_item(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PDF: &str = "ACME Corp - Confidential\n\nSection 1: Highlights\n\nThe quarterly review covers progress across all teams. Revenue grew in every\nregion, with the strongest gains.\n\nPage 1 of 3\nQuarterly Report 2026\n\n\x0cACME Corp - Confidential\n\nSection 2: Highlights\n\nHiring kept pace with demand and customer satisfaction scores im-\nproved.\n\nPage 2 of 3\nQuarterly Report 2026\n\n\x0cACME Corp - Confidential\n\nSection 3\n\n• Launch the dashboard\n\n3\nQuarterly Report 2026\n\n\n";

    #[test]
    fn removes_headers_footers_and_numbers() {
        let (out, rep) = clean(PDF, &CleanOptions::default(), &HashSet::new());
        assert!(!out.contains("ACME Corp"), "{out}");
        assert!(!out.contains("Quarterly Report 2026"), "{out}");
        assert!(!out.contains("Page 1 of 3"), "{out}");
        assert!(!out.contains("\n3\n"), "{out}");
        assert!(out.contains("every region, with"), "{out}");
        assert!(out.contains("improved."), "{out}");
        assert!(out.contains("- Launch the dashboard"), "{out}");
        assert_eq!(rep.pages, 3);
        assert_eq!(rep.count(Reason::HeaderFooter), 6);
    }

    #[test]
    fn contents_lines_not_joined() {
        let (out, _) = clean("Highlights ........ 2\nRisks ........ 3\n", &CleanOptions::default(), &HashSet::new());
        assert_eq!(out, "Highlights ........ 2\nRisks ........ 3\n");
    }

    #[test]
    fn keep_list_restores_line() {
        let mut keep = HashSet::new();
        keep.insert("ACME Corp - Confidential".to_string());
        let (out, _) = clean(PDF, &CleanOptions::default(), &keep);
        assert!(out.contains("ACME Corp"));
    }

    #[test]
    fn off_keeps_text() {
        let (out, rep) = clean("Hello\n\n\n\nWorld", &CleanOptions::preset(Preset::Off), &HashSet::new());
        assert_eq!(out, "Hello\n\n\n\nWorld\n");
        assert!(rep.removed.is_empty());
    }

    #[test]
    fn custom_rules() {
        let mut o = CleanOptions::default();
        o.custom_rules = "draft copy\n/^ref-\\d+$/".into();
        let (out, rep) = clean("Intro\n\nDRAFT COPY\n\nref-12\n\nBody", &o, &HashSet::new());
        assert!(!out.contains("DRAFT"));
        assert!(!out.contains("ref-12"));
        assert_eq!(rep.count(Reason::Custom), 2);
    }

    #[test]
    fn table_numbers_survive_without_pages() {
        let (out, _) = clean("| a | b |\n|---|---|\n| 1 | 2 |\n\nValue\n12\nmore", &CleanOptions::default(), &HashSet::new());
        assert!(out.contains("| 1 | 2 |"));
        assert!(out.contains("12"));
    }
}
