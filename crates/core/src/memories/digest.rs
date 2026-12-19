//! Extract only from the same bounded, masked text shown in a preview.
use super::{checked_parent, resolve, selected, sensitive_patterns, Preview};
use anyhow::{anyhow, ensure, Result};
use regex::Regex;
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

const MAX_SELECTION: usize = 32;
const MAX_GROUPS: usize = 100;
const MAX_EXCERPT: usize = 180;
const MAX_HEADINGS: usize = 5;

#[derive(Serialize)]
pub struct Analysis {
    pub items: Vec<Digest>,
    pub duplicates: Vec<Duplicate>,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct Digest {
    pub id: String,
    pub excerpt: String,
    pub headings: Vec<String>,
    pub lines: usize,
    pub redacted: usize,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct Duplicate {
    pub text: String,
    pub ids: Vec<String>,
}

pub fn analyze(home: &Path, ids: &[String]) -> Result<Analysis> {
    ensure!(
        (1..=MAX_SELECTION).contains(&ids.len()),
        "请选择 1 至 32 个文件 · Select 1 to 32 files"
    );
    analyze_current(home, ids).map_err(|_| anyhow!(
        "所选文件重复、已变化或无法安全读取，请重新盘点 · Duplicate, changed or unavailable selection. Refresh the inventory."
    ))
}

fn analyze_current(home: &Path, ids: &[String]) -> Result<Analysis> {
    let wanted: Vec<_> = ids.iter().map(String::as_str).collect();
    let paths = resolve(home, &wanted)?;
    let sensitive = sensitive_patterns()?;
    let template = Regex::new(concat!(
        r"(?i)\[redacted\]|\{\{|\$\{|<[^>]+>|\[\[|\b(?:TODO|TBD|FIXME|placeholder|lorem ipsum)\b|",
        r"\b(?:insert|replace|enter) .{0,60} here\b|占位符|请在此|待填写|待补充|待替换|此处填写"
    ))?;
    let mut occurrences = BTreeMap::<String, Vec<usize>>::new();
    let mut items = Vec::with_capacity(ids.len());
    for (index, id) in ids.iter().enumerate() {
        let preview = selected(home, &paths[id], id, &sensitive)?;
        items.push(extract(id, preview, &template, |line| {
            // Files are processed in selection order. Multiple occurrences
            // within a single file provide only one vote for this whole line.
            let files = occurrences.entry(line).or_default();
            if files.last() != Some(&index) {
                files.push(index);
            }
        }));
    }

    let mut shared: Vec<_> = occurrences
        .into_iter()
        .filter(|(_, files)| files.len() >= 2)
        .collect();
    // Most shared first, ties in deterministic whole-line order.
    shared.sort_by_key(|(_, files)| std::cmp::Reverse(files.len()));
    let truncated = shared.len() > MAX_GROUPS || items.iter().any(|item| item.truncated);
    let duplicates = shared
        .into_iter()
        .take(MAX_GROUPS)
        .map(|(text, files)| Duplicate {
            text,
            ids: files.into_iter().map(|i| ids[i].clone()).collect(),
        })
        .collect();

    // A file processed first could have changed while other files were read.
    // Recheck only the selected directory entries and fail the entire batch.
    for id in ids {
        checked_parent(home, &paths[id], id)?;
    }
    Ok(Analysis {
        items,
        duplicates,
        truncated,
    })
}

pub(super) fn fence(line: &str) -> Option<(char, usize)> {
    let marker = line.chars().next()?;
    if !matches!(marker, '`' | '~') {
        return None;
    }
    let run = line.chars().take_while(|c| *c == marker).count();
    (run >= 3).then_some((marker, run))
}

fn underline(line: &str) -> bool {
    let line = line.trim();
    line.len() >= 3 && (line.bytes().all(|b| b == b'=') || line.bytes().all(|b| b == b'-'))
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' |
        '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

fn extract(
    id: &str,
    preview: Preview,
    template: &Regex,
    mut add_line: impl FnMut(String),
) -> Digest {
    let mut item = Digest {
        id: id.to_owned(),
        excerpt: String::new(),
        headings: Vec::new(),
        lines: preview.text.lines().count(),
        redacted: preview.redacted,
        truncated: preview.truncated,
    };
    let mut lines = preview.text.lines().peekable();
    let mut block = None;
    let mut comment = false;
    let mut first = true;
    let mut header = None;
    while let Some(raw) = lines.next() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if first {
            first = false;
            if matches!(line, "---" | "+++") {
                header = Some(line);
                continue;
            }
        }
        if let Some(marker) = header {
            if line == marker || (marker == "---" && line == "...") {
                header = None;
            }
            continue;
        }
        if let Some((marker, width)) = block {
            if line.len() >= width && line.chars().all(|c| c == marker) {
                block = None;
            }
            continue;
        }
        if comment || line.contains("<!--") {
            comment = !line.contains("-->");
            continue;
        }
        if let Some(opening) = fence(line) {
            block = Some(opening);
            continue;
        }
        if line.starts_with('|') || underline(line) || template.is_match(line) {
            continue;
        }
        if line.starts_with('#') || lines.peek().is_some_and(|s| underline(s)) {
            let title = line.trim_start_matches('#').trim();
            if !title.is_empty() && item.headings.len() < MAX_HEADINGS {
                item.headings
                    .push(title.chars().take(MAX_EXCERPT).collect());
            }
            continue;
        }
        // Keep the complete line for comparison, including list markers,
        // qualifiers, case, punctuation and numbers. Never compare excerpts.
        let han = line.chars().filter(|c| is_han(*c)).count();
        let letters = line.bytes().filter(u8::is_ascii_alphabetic).count();
        let words = line
            .split_whitespace()
            .filter(|w| w.bytes().any(|b| b.is_ascii_alphabetic()))
            .count();
        if item.excerpt.is_empty() && (han >= 4 || (letters >= 8 && words >= 2)) {
            item.excerpt = line.chars().take(MAX_EXCERPT).collect();
        }
        if han >= 8 || (letters >= 20 && words >= 4) {
            add_line(line.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    item
}
