//! Rust port of packages.docx-engine.src.compare.alignUnits (packages/docx-engine/src/compare.ts:252).

use std::collections::HashMap;

use napi::bindgen_prelude::*;
use napi_derive::napi;

const LCS_GAP_CELLS: usize = 4_000_000;
const PAIR_REGION_MAX_CELLS: usize = 250_000;
const PAIR_THRESHOLD: f64 = 0.6;

/// ECMAScript WhiteSpace + LineTerminator characters matched by `/\s/`.
#[inline]
fn is_js_whitespace(c: char) -> bool {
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

fn comparable_text(text: &str, ignore_whitespace: bool, ignore_case: bool) -> String {
    let mut s = if ignore_whitespace {
        let mut out = String::with_capacity(text.len());
        let mut in_ws = false;
        let mut started = false;
        for c in text.chars() {
            if is_js_whitespace(c) {
                if started {
                    in_ws = true;
                }
            } else {
                if in_ws {
                    out.push(' ');
                    in_ws = false;
                }
                started = true;
                out.push(c);
            }
        }
        out
    } else {
        text.to_owned()
    };
    if ignore_case {
        s = s.to_lowercase();
    }
    s
}

fn longest_increasing(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut tails: Vec<usize> = Vec::new();
    let mut tail_at: Vec<usize> = Vec::new();
    let mut prev: Vec<isize> = vec![-1; pairs.len()];

    for (k, &(_, r)) in pairs.iter().enumerate() {
        let mut lo = 0usize;
        let mut hi = tails.len();
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if tails[mid] < r {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo == tails.len() {
            tails.push(r);
            tail_at.push(k);
        } else {
            tails[lo] = r;
            tail_at[lo] = k;
        }
        prev[k] = if lo > 0 { tail_at[lo - 1] as isize } else { -1 };
    }

    let mut out = Vec::with_capacity(tails.len());
    let mut cur: isize = tail_at.last().map(|&x| x as isize).unwrap_or(-1);
    while cur != -1 {
        let idx = cur as usize;
        out.push(pairs[idx]);
        cur = prev[idx];
    }
    out.reverse();
    out
}

fn lcs_pairs_str(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let n = a.len();
    let m = b.len();
    if n == 0 || m == 0 {
        return Vec::new();
    }
    let mut intern: HashMap<&str, u32> = HashMap::with_capacity(n + m);
    let mut next_id = 0u32;
    let mut a_ids = Vec::with_capacity(n);
    for s in a {
        let id = *intern.entry(s.as_str()).or_insert_with(|| {
            let id = next_id;
            next_id += 1;
            id
        });
        a_ids.push(id);
    }
    let mut b_ids = Vec::with_capacity(m);
    for s in b {
        let id = *intern.entry(s.as_str()).or_insert_with(|| {
            let id = next_id;
            next_id += 1;
            id
        });
        b_ids.push(id);
    }

    let w = m + 1;
    let mut lcs = vec![0i32; (n + 1) * w];
    for i in (0..n).rev() {
        let ai = a_ids[i];
        let row = i * w;
        let next_row = (i + 1) * w;
        for j in (0..m).rev() {
            lcs[row + j] = if ai == b_ids[j] {
                lcs[next_row + j + 1] + 1
            } else {
                lcs[next_row + j].max(lcs[row + j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < n && j < m {
        if a_ids[i] == b_ids[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if lcs[(i + 1) * w + j] >= lcs[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn anchor_pairs(left: &[String], right: &[String]) -> Vec<(usize, usize)> {
    let mut left_count: HashMap<&str, u32> = HashMap::with_capacity(left.len());
    for t in left {
        *left_count.entry(t.as_str()).or_insert(0) += 1;
    }
    let mut right_count: HashMap<&str, u32> = HashMap::with_capacity(right.len());
    for t in right {
        *right_count.entry(t.as_str()).or_insert(0) += 1;
    }

    let mut right_index: HashMap<&str, usize> = HashMap::with_capacity(right.len());
    for (j, t) in right.iter().enumerate() {
        if right_count.get(t.as_str()) == Some(&1) && left_count.get(t.as_str()) == Some(&1) {
            right_index.insert(t.as_str(), j);
        }
    }

    let mut candidates = Vec::new();
    for (i, t) in left.iter().enumerate() {
        if let Some(&j) = right_index.get(t.as_str()) {
            candidates.push((i, j));
        }
    }
    let unique = longest_increasing(&candidates);

    let mut out = Vec::with_capacity(unique.len());
    let mut li = 0usize;
    let mut ri = 0usize;

    let fill_gap = |li: usize, l_end: usize, ri: usize, r_end: usize, out: &mut Vec<(usize, usize)>| {
        let n = l_end - li;
        let m = r_end - ri;
        if n > 0 && m > 0 && n.saturating_mul(m) <= LCS_GAP_CELLS {
            for (l, r) in lcs_pairs_str(&left[li..l_end], &right[ri..r_end]) {
                out.push((li + l, ri + r));
            }
        }
    };

    for (l, r) in unique {
        fill_gap(li, l, ri, r, &mut out);
        out.push((l, r));
        li = l + 1;
        ri = r + 1;
    }
    fill_gap(li, left.len(), ri, right.len(), &mut out);
    out
}

/// Tokenize text matching JS `/\S+|\s+/g` and intern tokens to u32 IDs.
fn tokenize_interned<'a>(
    text: &'a str,
    intern: &mut HashMap<&'a str, u32>,
    next_id: &mut u32,
) -> Vec<u32> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    let bytes = text.as_bytes();
    if text.is_ascii() {
        let len = bytes.len();
        let mut i = 0usize;
        while i < len {
            let ws = is_js_whitespace(bytes[i] as char);
            let start = i;
            i += 1;
            while i < len && is_js_whitespace(bytes[i] as char) == ws {
                i += 1;
            }
            let slice = &text[start..i];
            let id = *intern.entry(slice).or_insert_with(|| {
                let id = *next_id;
                *next_id += 1;
                id
            });
            tokens.push(id);
        }
        return tokens;
    }

    let mut iter = text.char_indices();
    let Some((mut start, first_c)) = iter.next() else {
        return tokens;
    };
    let mut cur_ws = is_js_whitespace(first_c);
    for (idx, c) in iter {
        let ws = is_js_whitespace(c);
        if ws != cur_ws {
            let slice = &text[start..idx];
            let id = *intern.entry(slice).or_insert_with(|| {
                let id = *next_id;
                *next_id += 1;
                id
            });
            tokens.push(id);
            start = idx;
            cur_ws = ws;
        }
    }
    let slice = &text[start..];
    let id = *intern.entry(slice).or_insert_with(|| {
        let id = *next_id;
        *next_id += 1;
        id
    });
    tokens.push(id);
    tokens
}

/// Fast LCS length using prefix/suffix trimming and two-row O(min(n, m)) DP.
fn lcs_len_u32(a: &[u32], b: &[u32]) -> usize {
    let mut a_start = 0usize;
    let mut a_end = a.len();
    let mut b_start = 0usize;
    let mut b_end = b.len();

    while a_start < a_end && b_start < b_end && a[a_start] == b[b_start] {
        a_start += 1;
        b_start += 1;
    }
    while a_start < a_end && b_start < b_end && a[a_end - 1] == b[b_end - 1] {
        a_end -= 1;
        b_end -= 1;
    }

    let prefix_suffix = a_start + (a.len() - a_end);
    let mut a_sub = &a[a_start..a_end];
    let mut b_sub = &b[b_start..b_end];
    if a_sub.is_empty() || b_sub.is_empty() {
        return prefix_suffix;
    }
    if a_sub.len() < b_sub.len() {
        std::mem::swap(&mut a_sub, &mut b_sub);
    }
    let m = b_sub.len();
    let mut prev = vec![0u32; m + 1];
    let mut curr = vec![0u32; m + 1];
    for &ai in a_sub {
        for j in 0..m {
            curr[j + 1] = if ai == b_sub[j] {
                prev[j] + 1
            } else {
                prev[j + 1].max(curr[j])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prefix_suffix + prev[m] as usize
}

#[inline]
fn similarity_tokens(a: &[u32], b: &[u32]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let min_len = a.len().min(b.len());
    let total = a.len() + b.len();
    // Upper bound check: if even matching all tokens of the shorter side is < PAIR_THRESHOLD, skip DP
    if ((2 * min_len) as f64) / (total as f64) < PAIR_THRESHOLD {
        return 0.0;
    }
    let common = lcs_len_u32(a, b);
    ((2 * common) as f64) / (total as f64)
}

#[derive(Clone, Copy)]
enum AlignOp {
    Pair(usize, usize),
    Removed(usize),
    Added(usize),
}

fn pair_region(
    left_range: std::ops::Range<usize>,
    right_range: std::ops::Range<usize>,
    left_tokens: &[Vec<u32>],
    right_tokens: &[Vec<u32>],
    out: &mut Vec<AlignOp>,
) {
    let n = left_range.len();
    let m = right_range.len();
    if n == 0 {
        for r in right_range {
            out.push(AlignOp::Added(r));
        }
        return;
    }
    if m == 0 {
        for l in left_range {
            out.push(AlignOp::Removed(l));
        }
        return;
    }
    if n.saturating_mul(m) > PAIR_REGION_MAX_CELLS {
        for l in left_range {
            out.push(AlignOp::Removed(l));
        }
        for r in right_range {
            out.push(AlignOp::Added(r));
        }
        return;
    }

    let w = m + 1;
    let mut dp = vec![0.0f64; (n + 1) * w];
    let mut paired = vec![-1i8; (n + 1) * w];
    let l_off = left_range.start;
    let r_off = right_range.start;

    for i in 1..=n {
        let lt = &left_tokens[l_off + i - 1];
        let row = i * w;
        let prev_row = (i - 1) * w;
        for j in 1..=m {
            let mut best = dp[prev_row + j];
            let mut from: i8 = -1;
            let left_val = dp[row + j - 1];
            if left_val > best {
                best = left_val;
                from = -2;
            }
            let sim = similarity_tokens(lt, &right_tokens[r_off + j - 1]);
            if sim >= PAIR_THRESHOLD {
                let diag = dp[prev_row + j - 1] + sim;
                if diag > best {
                    best = diag;
                    from = -3;
                }
            }
            dp[row + j] = best;
            paired[row + j] = from;
        }
    }

    let mut i = n;
    let mut j = m;
    let mut region = Vec::with_capacity(n + m);
    while i > 0 || j > 0 {
        let from = if i > 0 && j > 0 { paired[i * w + j] } else { -1 };
        if from == -3 {
            region.push(AlignOp::Pair(l_off + i - 1, r_off + j - 1));
            i -= 1;
            j -= 1;
        } else if from == -2 {
            region.push(AlignOp::Added(r_off + j - 1));
            j -= 1;
        } else if i > 0 {
            region.push(AlignOp::Removed(l_off + i - 1));
            i -= 1;
        } else {
            region.push(AlignOp::Added(r_off + j - 1));
            j -= 1;
        }
    }
    region.reverse();
    out.extend(region);
}

#[napi(js_name = "alignUnits", catch_unwind)]
pub fn align_units<'a>(
    env: &'a Env,
    left: Array<'a>,
    right: Array<'a>,
    rules: Object<'a>,
) -> Result<Array<'a>> {
    let ignore_whitespace: bool = rules.get("ignoreWhitespace")?.unwrap_or(false);
    let ignore_case: bool = rules.get("ignoreCase")?.unwrap_or(false);

    let left_len = left.len() as usize;
    let right_len = right.len() as usize;

    let mut left_texts = Vec::with_capacity(left_len);
    for i in 0..left_len {
        let unit: Object = left.get(i as u32)?.ok_or_else(|| Error::from_reason("missing left unit"))?;
        let text: String = unit.get("text")?.unwrap_or_default();
        left_texts.push(text);
    }

    let mut right_texts = Vec::with_capacity(right_len);
    for i in 0..right_len {
        let unit: Object = right.get(i as u32)?.ok_or_else(|| Error::from_reason("missing right unit"))?;
        let text: String = unit.get("text")?.unwrap_or_default();
        right_texts.push(text);
    }

    let left_cmp: Vec<String> = left_texts
        .iter()
        .map(|t| comparable_text(t, ignore_whitespace, ignore_case))
        .collect();
    let right_cmp: Vec<String> = right_texts
        .iter()
        .map(|t| comparable_text(t, ignore_whitespace, ignore_case))
        .collect();

    let anchors = anchor_pairs(&left_cmp, &right_cmp);

    // Pre-tokenize only units that fall inside unanchored gaps
    let mut left_tokens: Vec<Vec<u32>> = vec![Vec::new(); left_len];
    let mut right_tokens: Vec<Vec<u32>> = vec![Vec::new(); right_len];
    let mut intern: HashMap<&str, u32> = HashMap::new();
    let mut next_id = 0u32;

    let mut li = 0usize;
    let mut ri = 0usize;
    for &(l, r) in &anchors {
        if l > li && r > ri {
            for idx in li..l {
                if left_tokens[idx].is_empty() && !left_texts[idx].is_empty() {
                    left_tokens[idx] = tokenize_interned(&left_texts[idx], &mut intern, &mut next_id);
                }
            }
            for idx in ri..r {
                if right_tokens[idx].is_empty() && !right_texts[idx].is_empty() {
                    right_tokens[idx] = tokenize_interned(&right_texts[idx], &mut intern, &mut next_id);
                }
            }
        }
        li = l + 1;
        ri = r + 1;
    }
    if left_len > li && right_len > ri {
        for idx in li..left_len {
            if left_tokens[idx].is_empty() && !left_texts[idx].is_empty() {
                left_tokens[idx] = tokenize_interned(&left_texts[idx], &mut intern, &mut next_id);
            }
        }
        for idx in ri..right_len {
            if right_tokens[idx].is_empty() && !right_texts[idx].is_empty() {
                right_tokens[idx] = tokenize_interned(&right_texts[idx], &mut intern, &mut next_id);
            }
        }
    }

    let mut ops = Vec::with_capacity(left_len.max(right_len));
    li = 0;
    ri = 0;
    for (l, r) in anchors {
        pair_region(li..l, ri..r, &left_tokens, &right_tokens, &mut ops);
        ops.push(AlignOp::Pair(l, r));
        li = l + 1;
        ri = r + 1;
    }
    pair_region(li..left_len, ri..right_len, &left_tokens, &right_tokens, &mut ops);

    let mut out = env.create_array(ops.len() as u32)?;
    for (idx, op) in ops.into_iter().enumerate() {
        let mut entry = Object::new(env)?;
        match op {
            AlignOp::Pair(l, r) => {
                entry.set("kind", "pair")?;
                let lu: Unknown<'a> = left.get(l as u32)?.unwrap();
                let ru: Unknown<'a> = right.get(r as u32)?.unwrap();
                entry.set("left", lu)?;
                entry.set("right", ru)?;
            }
            AlignOp::Removed(l) => {
                entry.set("kind", "removed")?;
                let lu: Unknown<'a> = left.get(l as u32)?.unwrap();
                entry.set("left", lu)?;
            }
            AlignOp::Added(r) => {
                entry.set("kind", "added")?;
                let ru: Unknown<'a> = right.get(r as u32)?.unwrap();
                entry.set("right", ru)?;
            }
        }
        out.set(idx as u32, entry)?;
    }
    Ok(out)
}
