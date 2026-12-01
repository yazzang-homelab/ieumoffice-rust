//! Rust port of packages.docx-engine.src.xml-namespaces.bindUnboundPrefixes
//! (packages/docx-engine/src/xml-namespaces.ts:82).

use std::collections::{HashMap, HashSet};

use napi::bindgen_prelude::*;
use napi_derive::napi;

const KNOWN_NAMESPACES: &[(&str, &str)] = &[
    ("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
    ("r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
    ("wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
    ("wp14", "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing"),
    ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("a14", "http://schemas.microsoft.com/office/drawing/2010/main"),
    ("pic", "http://schemas.openxmlformats.org/drawingml/2006/picture"),
    ("c", "http://schemas.openxmlformats.org/drawingml/2006/chart"),
    ("cx", "http://schemas.microsoft.com/office/drawing/2014/chartex"),
    ("cx1", "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex"),
    ("cx2", "http://schemas.microsoft.com/office/drawing/2015/10/21/chartex"),
    ("cx3", "http://schemas.microsoft.com/office/drawing/2016/5/9/chartex"),
    ("cx4", "http://schemas.microsoft.com/office/drawing/2016/5/10/chartex"),
    ("cx5", "http://schemas.microsoft.com/office/drawing/2016/5/11/chartex"),
    ("cx6", "http://schemas.microsoft.com/office/drawing/2016/5/12/chartex"),
    ("cx7", "http://schemas.microsoft.com/office/drawing/2016/5/13/chartex"),
    ("cx8", "http://schemas.microsoft.com/office/drawing/2016/5/14/chartex"),
    ("wps", "http://schemas.microsoft.com/office/word/2010/wordprocessingShape"),
    ("wpg", "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"),
    ("wpc", "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas"),
    ("wpi", "http://schemas.microsoft.com/office/word/2010/wordprocessingInk"),
    ("wne", "http://schemas.microsoft.com/office/word/2006/wordml"),
    ("aink", "http://schemas.microsoft.com/office/drawing/2016/ink"),
    ("am3d", "http://schemas.microsoft.com/office/drawing/2017/model3d"),
    ("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
    ("m", "http://schemas.openxmlformats.org/officeDocument/2006/math"),
    ("v", "urn:schemas-microsoft-com:vml"),
    ("o", "urn:schemas-microsoft-com:office:office"),
    ("w10", "urn:schemas-microsoft-com:office:word"),
    ("w14", "http://schemas.microsoft.com/office/word/2010/wordml"),
    ("w15", "http://schemas.microsoft.com/office/word/2012/wordml"),
    ("w16", "http://schemas.microsoft.com/office/word/2018/wordml"),
    ("w16cex", "http://schemas.microsoft.com/office/word/2018/wordml/cex"),
    ("w16cid", "http://schemas.microsoft.com/office/word/2016/wordml/cid"),
    ("w16du", "http://schemas.microsoft.com/office/word/2023/wordml/word16du"),
    ("w16sdtdh", "http://schemas.microsoft.com/office/word/2020/wordml/sdtdatahash"),
    ("w16sdtfl", "http://schemas.microsoft.com/office/word/2024/wordml/sdtformatlock"),
    ("w16se", "http://schemas.microsoft.com/office/word/2015/wordml/symex"),
    ("asvg", "http://schemas.microsoft.com/office/drawing/2016/SVG/main"),
];

#[inline]
fn is_js_ws_char(c: char) -> bool {
    if c.is_ascii() {
        matches!(c as u8, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
    } else {
        matches!(
            c,
            '\u{00A0}'
                | '\u{1680}'
                | '\u{2000}'..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
        )
    }
}

#[inline]
fn is_js_ws_byte_at(b: &[u8], i: usize) -> Option<usize> {
    let c = b[i];
    if c < 0x80 {
        if matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
            Some(1)
        } else {
            None
        }
    } else {
        if !matches!(c, 0xC2 | 0xE1 | 0xE2 | 0xE3 | 0xEF) {
            return None;
        }
        let len = if c < 0xE0 {
            2
        } else if c < 0xF0 {
            3
        } else {
            4
        };
        if i + len > b.len() {
            return None;
        }
        let s = std::str::from_utf8(&b[i..i + len]).ok()?;
        let ch = s.chars().next()?;
        if is_js_ws_char(ch) {
            Some(len)
        } else {
            None
        }
    }
}

#[inline]
fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
fn is_name_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-'
}

fn find_bytes(haystack: &[u8], start: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(start);
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

/// Skip `PROLOG = /^(?:\s*(?:<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\?[\s\S]*?\?>))*/`
fn skip_prolog(b: &[u8]) -> usize {
    let mut i = 0usize;
    loop {
        let saved = i;
        while i < b.len() {
            if let Some(len) = is_js_ws_byte_at(b, i) {
                i += len;
            } else {
                break;
            }
        }
        if i + 4 <= b.len() && &b[i..i + 4] == b"<!--" {
            if let Some(end) = find_bytes(b, i + 4, b"-->") {
                i = end + 3;
                continue;
            }
        } else if i + 9 <= b.len() && &b[i..i + 9] == b"<![CDATA[" {
            if let Some(end) = find_bytes(b, i + 9, b"]]>") {
                i = end + 3;
                continue;
            }
        } else if i + 2 <= b.len() && &b[i..i + 2] == b"<?" {
            if let Some(end) = find_bytes(b, i + 2, b"?>") {
                i = end + 2;
                continue;
            }
        }
        // In JS, PROLOG ends with `)*` so trailing whitespace after the last skipped block is NOT consumed
        // unless another skipped block follows. Wait: `(?:\s*(?:SKIPPED))*` stops at `saved`!
        return saved;
    }
}

/// Find end of tag starting at `start` (where `b[start] == b'<'`), respecting quotes.
/// Matches `(?:"[^"]*"|'[^']*'|[^"'>])*>`.
fn scan_tag_close(b: &[u8], mut i: usize) -> Option<usize> {
    while i < b.len() {
        match b[i] {
            b'>' => return Some(i),
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += 1;
                }
                if i >= b.len() {
                    return None;
                }
                i += 1;
            }
            b'\'' => {
                i += 1;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                if i >= b.len() {
                    return None;
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Match `ROOT = /<([A-Za-z_][\w.-]*:)?[A-Za-z_][\w.-]*(?:\s(?:"[^"]*"|'[^']*'|[^"'>])*)?>/`
/// starting at `after_prolog`. Returns `(start, end_exclusive)`.
fn root_of(b: &[u8]) -> Option<(usize, usize)> {
    let mut i = skip_prolog(b);
    while i < b.len() {
        let rel = b[i..].iter().position(|&c| c == b'<')?;
        let lt = i + rel;
        let mut p = lt + 1;
        if p >= b.len() || !is_name_start(b[p]) {
            i = lt + 1;
            continue;
        }
        p += 1;
        while p < b.len() && is_name_cont(b[p]) {
            p += 1;
        }
        if p < b.len() && b[p] == b':' {
            p += 1;
            if p >= b.len() || !is_name_start(b[p]) {
                i = lt + 1;
                continue;
            }
            p += 1;
            while p < b.len() && is_name_cont(b[p]) {
                p += 1;
            }
        }
        if p < b.len() && b[p] == b'>' {
            return Some((lt, p + 1));
        }
        if p < b.len() && is_js_ws_byte_at(b, p).is_some() {
            if let Some(gt) = scan_tag_close(b, p) {
                return Some((lt, gt + 1));
            }
        }
        i = lt + 1;
    }
    None
}

/// Extract prefixes from `PREFIX_LIST` occurrences in `slice`.
fn collect_prefix_list<'a>(slice: &'a str, out: &mut Vec<&'a str>) {
    let b = slice.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        let Some(ws_len) = is_js_ws_byte_at(b, i) else {
            i += 1;
            continue;
        };
        let mut p = i + ws_len;
        let matched_name = if b[p..].starts_with(b"Requires") {
            p += 8;
            true
        } else if p < b.len() && is_name_start(b[p]) {
            p += 1;
            while p < b.len() && is_name_cont(b[p]) {
                p += 1;
            }
            if p < b.len() && b[p] == b':' {
                p += 1;
                if b[p..].starts_with(b"Ignorable") {
                    p += 9;
                    true
                } else if b[p..].starts_with(b"MustUnderstand") {
                    p += 14;
                    true
                } else if b[p..].starts_with(b"ProcessContent") {
                    p += 14;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };

        if !matched_name {
            i += ws_len;
            continue;
        }
        while p < b.len() {
            if let Some(l) = is_js_ws_byte_at(b, p) {
                p += l;
            } else {
                break;
            }
        }
        if p >= b.len() || b[p] != b'=' {
            i += ws_len;
            continue;
        }
        p += 1;
        while p < b.len() {
            if let Some(l) = is_js_ws_byte_at(b, p) {
                p += l;
            } else {
                break;
            }
        }
        if p >= b.len() || (b[p] != b'"' && b[p] != b'\'') {
            i += ws_len;
            continue;
        }
        let quote = b[p];
        p += 1;
        let val_start = p;
        while p < b.len() && b[p] != quote {
            p += 1;
        }
        if p >= b.len() {
            i += ws_len;
            continue;
        }
        let val = &slice[val_start..p];
        for tok in val.split(is_js_ws_char) {
            let prefix = tok.split(':').next().unwrap_or("");
            out.push(prefix);
        }
        i = p + 1;
    }
}

/// Scan attributes matching `ATTR = /\s([A-Za-z_][\w.-]*):([\w.-]+)\s*=/g`.
fn scan_attrs<'a>(
    attrs: &'a str,
    wanted: &HashMap<&str, usize>,
    declared: &mut Vec<&'a str>,
    used: &mut Vec<&'a str>,
) {
    let b = attrs.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        let Some(ws_len) = is_js_ws_byte_at(b, i) else {
            i += 1;
            continue;
        };
        let p_start = i + ws_len;
        if p_start >= b.len() || !is_name_start(b[p_start]) {
            i += ws_len;
            continue;
        }
        let mut p = p_start + 1;
        while p < b.len() && is_name_cont(b[p]) {
            p += 1;
        }
        if p >= b.len() || b[p] != b':' {
            i += ws_len;
            continue;
        }
        let prefix = &attrs[p_start..p];
        p += 1;
        let local_start = p;
        while p < b.len() && is_name_cont(b[p]) {
            p += 1;
        }
        if p == local_start {
            i += ws_len;
            continue;
        }
        let local = &attrs[local_start..p];
        while p < b.len() {
            if let Some(l) = is_js_ws_byte_at(b, p) {
                p += l;
            } else {
                break;
            }
        }
        if p < b.len() && b[p] == b'=' {
            if prefix == "xmlns" {
                declared.push(local);
            } else if wanted.contains_key(prefix) {
                used.push(prefix);
            }
            i = p + 1;
        } else {
            i += ws_len;
        }
    }
}

#[napi(js_name = "bindUnboundPrefixes", catch_unwind)]
pub fn bind_unbound_prefixes(
    xml: String,
    donors: Option<HashMap<String, String>>,
) -> Result<String> {
    let b = xml.as_bytes();
    let Some((root_start, root_end)) = root_of(b) else {
        return Ok(xml);
    };
    let root = &xml[root_start..root_end];

    let mut ns_map: HashMap<&str, &str> = HashMap::with_capacity(KNOWN_NAMESPACES.len() + donors.as_ref().map_or(0, |d| d.len()));
    let mut ns_order: Vec<(&str, &str)> = Vec::with_capacity(KNOWN_NAMESPACES.len() + donors.as_ref().map_or(0, |d| d.len()));
    if let Some(ref d) = donors {
        for (k, v) in d {
            ns_map.insert(k.as_str(), v.as_str());
        }
    }
    for &(k, v) in KNOWN_NAMESPACES {
        ns_map.insert(k, v);
    }
    for (&k, &v) in &ns_map {
        ns_order.push((k, v));
    }

    let mut listed: HashSet<&str> = HashSet::new();
    let has_listed_trigger = xml.contains("Requires=") || xml.contains(":Ignorable=");
    if has_listed_trigger {
        let mut tmp = Vec::new();
        collect_prefix_list(&xml, &mut tmp);
        for p in tmp {
            listed.insert(p);
        }
    }

    let mut wanted: HashMap<&str, usize> = HashMap::new();
    let mut wanted_list: Vec<(&str, &str)> = Vec::new();
    for &(p, uri) in &ns_order {
        let xmlns_pat = format!("xmlns:{p}=");
        if root.contains(&xmlns_pat) {
            continue;
        }
        let lt_pat = format!("<{p}:");
        let sp_pat = format!(" {p}:");
        if xml.contains(&lt_pat) || xml.contains(&sp_pat) || listed.contains(p) {
            let idx = wanted_list.len();
            wanted.insert(p, idx);
            wanted_list.push((p, uri));
        }
    }

    if wanted.is_empty() {
        return Ok(xml);
    }

    let mut unbound_order: Vec<usize> = Vec::with_capacity(wanted.len());
    let mut unbound_set: HashSet<usize> = HashSet::with_capacity(wanted.len());
    let mut scopes: Vec<Vec<&str>> = Vec::new();

    let mut i = root_start;
    let mut declared: Vec<&str> = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    let mut listed_buf: Vec<&str> = Vec::new();

    while i < b.len() && unbound_set.len() < wanted.len() {
        let Some(rel) = b[i..].iter().position(|&c| c == b'<') else {
            break;
        };
        let lt = i + rel;
        if lt + 4 <= b.len() && &b[lt..lt + 4] == b"<!--" {
            if let Some(end) = find_bytes(b, lt + 4, b"-->") {
                i = end + 3;
                continue;
            }
        } else if lt + 9 <= b.len() && &b[lt..lt + 9] == b"<![CDATA[" {
            if let Some(end) = find_bytes(b, lt + 9, b"]]>") {
                i = end + 3;
                continue;
            }
        } else if lt + 2 <= b.len() && &b[lt..lt + 2] == b"<?" {
            if let Some(end) = find_bytes(b, lt + 2, b"?>") {
                i = end + 2;
                continue;
            }
        }

        let mut p = lt + 1;
        let is_close = p < b.len() && b[p] == b'/';
        if is_close {
            p += 1;
        }
        if p >= b.len() || !is_name_start(b[p]) {
            i = lt + 1;
            continue;
        }
        let name_start = p;
        p += 1;
        while p < b.len() && is_name_cont(b[p]) {
            p += 1;
        }
        let first_name = &xml[name_start..p];
        let prefixed = p < b.len() && b[p] == b':';
        if prefixed {
            let mut q = p + 1;
            let local_start = q;
            while q < b.len() && is_name_cont(b[q]) {
                q += 1;
            }
            if q > local_start {
                p = q;
            } else {
                // `(?::[\w.-]+)?` did not match empty suffix: `:` stays part of attrs!
            }
        }
        let attrs_start = p;
        let Some(gt) = scan_tag_close(b, attrs_start) else {
            i = lt + 1;
            continue;
        };
        i = gt + 1;

        if is_close {
            scopes.pop();
            continue;
        }

        let attrs = &xml[attrs_start..gt];
        declared.clear();
        used.clear();

        if prefixed && wanted.contains_key(first_name) {
            used.push(first_name);
        }
        scan_attrs(attrs, &wanted, &mut declared, &mut used);

        if !listed.is_empty() && (attrs.contains("Requires") || attrs.contains(":Ignorable")) {
            listed_buf.clear();
            collect_prefix_list(attrs, &mut listed_buf);
            for tok_prefix in &listed_buf {
                if wanted.contains_key(tok_prefix) {
                    used.push(tok_prefix);
                }
            }
        }

        for &u in &used {
            if !declared.contains(&u) && !scopes.iter().any(|sc| sc.contains(&u)) {
                if let Some(&idx) = wanted.get(u) {
                    if unbound_set.insert(idx) {
                        unbound_order.push(idx);
                    }
                }
            }
        }

        if !attrs.trim_end_matches(is_js_ws_char).ends_with('/') {
            scopes.push(declared.clone());
        }
    }

    if unbound_order.is_empty() {
        return Ok(xml);
    }

    let at = root_end - 1;
    let mut decls = String::with_capacity(unbound_order.len() * 64);
    for idx in unbound_order {
        let (p, uri) = wanted_list[idx];
        decls.push_str(" xmlns:");
        decls.push_str(p);
        decls.push_str("=\"");
        decls.push_str(uri);
        decls.push('"');
    }

    let mut out = String::with_capacity(xml.len() + decls.len());
    out.push_str(&xml[..at]);
    out.push_str(&decls);
    out.push_str(&xml[at..]);
    Ok(out)
}
