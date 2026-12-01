//! Rust port of packages.docx-engine.src.compare.paragraphChunks (packages/docx-engine/src/compare.ts:418).

use std::collections::HashMap;

use napi::bindgen_prelude::*;
use napi_derive::napi;

#[inline]
fn is_js_whitespace_u16(u: u16) -> bool {
    if u < 0x80 {
        matches!(u, 0x20 | 0x09 | 0x0A | 0x0D | 0x0B | 0x0C)
    } else {
        matches!(
            u,
            0x00A0
                | 0x1680
                | 0x2000..=0x200A
                | 0x2028
                | 0x2029
                | 0x202F
                | 0x205F
                | 0x3000
                | 0xFEFF
        )
    }
}

#[derive(Clone, PartialEq, Eq)]
struct RunStyle {
    style_id: Option<String>,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    dstrike: bool,
    color: Option<String>,
    size_half_points: Option<u64>,
    font: Option<String>,
    font_ascii: Option<String>,
    east_asia_font: Option<String>,
    highlight: Option<String>,
    shading: Option<String>,
    vert_align: Option<String>,
    caps: Option<String>,
    vanish: bool,
    char_spacing_twips: Option<u64>,
    char_scale_pct: Option<u64>,
    rtl: bool,
}

#[inline]
fn num_bits(v: Option<f64>) -> Option<u64> {
    v.and_then(|f| {
        if f.is_finite() {
            Some(if f == 0.0 { 0.0f64.to_bits() } else { f.to_bits() })
        } else {
            None
        }
    })
}

fn read_run_style(obj: &Object<'_>) -> Result<RunStyle> {
    Ok(RunStyle {
        style_id: obj.get("styleId")?,
        bold: obj.get::<bool>("bold")?.unwrap_or(false),
        italic: obj.get::<bool>("italic")?.unwrap_or(false),
        underline: obj.get::<bool>("underline")?.unwrap_or(false),
        strike: obj.get::<bool>("strike")?.unwrap_or(false),
        dstrike: obj.get::<bool>("dstrike")?.unwrap_or(false),
        color: obj.get("color")?,
        size_half_points: num_bits(obj.get("sizeHalfPoints")?),
        font: obj.get("font")?,
        font_ascii: obj.get("fontAscii")?,
        east_asia_font: obj.get("eastAsiaFont")?,
        highlight: obj.get("highlight")?,
        shading: obj.get("shading")?,
        vert_align: obj.get("vertAlign")?,
        caps: obj.get("caps")?,
        vanish: obj.get::<bool>("vanish")?.unwrap_or(false),
        char_spacing_twips: num_bits(obj.get("charSpacingTwips")?),
        char_scale_pct: num_bits(obj.get("charScalePct")?),
        rtl: obj.get::<bool>("rtl")?.unwrap_or(false),
    })
}

struct Tok {
    start: u32,
    end: u32,
    is_ws: bool,
    norm_id: u32,
}

#[derive(Hash, PartialEq, Eq)]
enum NormKey {
    U16(Vec<u16>),
    Str(String),
}

fn intern_u16(
    slice: &[u16],
    ignore_whitespace: bool,
    ignore_case: bool,
    is_ws: bool,
    intern: &mut HashMap<NormKey, u32>,
    next_id: &mut u32,
) -> u32 {
    if is_ws && ignore_whitespace {
        let key = NormKey::U16(vec![b' ' as u16]);
        return *intern.entry(key).or_insert_with(|| {
            let id = *next_id;
            *next_id += 1;
            id
        });
    }
    if !ignore_case {
        let key = NormKey::U16(slice.to_vec());
        return *intern.entry(key).or_insert_with(|| {
            let id = *next_id;
            *next_id += 1;
            id
        });
    }
    // Lowercase in UTF-8 (fast path for ASCII, full Unicode otherwise)
    let is_ascii = slice.iter().all(|&u| u < 0x80);
    if is_ascii {
        let lower: Vec<u16> = slice
            .iter()
            .map(|&u| {
                let b = u as u8;
                if b.is_ascii_uppercase() {
                    (b + 32) as u16
                } else {
                    u
                }
            })
            .collect();
        let key = NormKey::U16(lower);
        *intern.entry(key).or_insert_with(|| {
            let id = *next_id;
            *next_id += 1;
            id
        })
    } else {
        let s = String::from_utf16_lossy(slice).to_lowercase();
        let key = NormKey::Str(s);
        *intern.entry(key).or_insert_with(|| {
            let id = *next_id;
            *next_id += 1;
            id
        })
    }
}

fn tokenize_utf16(
    u16s: &[u16],
    char_mode: bool,
    ignore_whitespace: bool,
    ignore_case: bool,
    intern: &mut HashMap<NormKey, u32>,
    next_id: &mut u32,
) -> Vec<Tok> {
    let n = u16s.len();
    let mut out = Vec::with_capacity(if char_mode { n } else { n / 4 + 1 });
    let mut i = 0usize;
    while i < n {
        let ws = is_js_whitespace_u16(u16s[i]);
        let start = i;
        if char_mode && !ws {
            i += 1;
        } else {
            i += 1;
            while i < n && is_js_whitespace_u16(u16s[i]) == ws {
                i += 1;
            }
        }
        let norm_id = intern_u16(&u16s[start..i], ignore_whitespace, ignore_case, ws, intern, next_id);
        out.push(Tok {
            start: start as u32,
            end: i as u32,
            is_ws: ws,
            norm_id,
        });
    }
    out
}

fn lcs_pairs_tokens(a: &[Tok], b: &[Tok]) -> Vec<(usize, usize)> {
    let n = a.len();
    let m = b.len();
    let mut out = Vec::with_capacity(n.min(m));
    let mut p = 0usize;
    while p < n && p < m && a[p].norm_id == b[p].norm_id {
        out.push((p, p));
        p += 1;
    }
    let a_rem = &a[p..];
    let b_rem = &b[p..];
    let nr = a_rem.len();
    let mr = b_rem.len();
    if nr == 0 || mr == 0 {
        return out;
    }

    let w = mr + 1;
    let mut lcs = vec![0i32; (nr + 1) * w];
    for i in (0..nr).rev() {
        let ai = a_rem[i].norm_id;
        let row = i * w;
        let next_row = (i + 1) * w;
        for j in (0..mr).rev() {
            lcs[row + j] = if ai == b_rem[j].norm_id {
                lcs[next_row + j + 1] + 1
            } else {
                lcs[next_row + j].max(lcs[row + j + 1])
            };
        }
    }

    let mut i = 0usize;
    let mut j = 0usize;
    while i < nr && j < mr {
        if a_rem[i].norm_id == b_rem[j].norm_id {
            out.push((p + i, p + j));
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

#[inline]
fn run_index_at(starts: &[u32], offset: u32) -> Option<usize> {
    if starts.is_empty() {
        return None;
    }
    let mut lo = 0isize;
    let mut hi = (starts.len() as isize) - 1;
    let mut ans = -1isize;
    while lo <= hi {
        let mid = (lo + hi) >> 1;
        if starts[mid as usize] <= offset {
            ans = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    if ans >= 0 { Some(ans as usize) } else { None }
}

#[derive(Clone, Copy)]
enum Chunk {
    Keep([u32; 2], [u32; 2]),
    Del([u32; 2]),
    Ins([u32; 2]),
}

fn push_merged(out: &mut Vec<Chunk>, chunk: Chunk) {
    match (out.last_mut(), chunk) {
        (Some(Chunk::Del(last_r)), Chunk::Del(r)) if last_r[1] == r[0] => {
            last_r[1] = r[1];
        }
        (Some(Chunk::Ins(last_r)), Chunk::Ins(r)) if last_r[1] == r[0] => {
            last_r[1] = r[1];
        }
        _ => out.push(chunk),
    }
}

fn read_runs<'a>(
    runs_arr: &Array<'a>,
    need_styles: bool,
) -> Result<(Vec<u16>, Vec<u32>, Vec<RunStyle>)> {
    let len = runs_arr.len() as usize;
    let mut u16s = Vec::new();
    let mut starts = Vec::with_capacity(len);
    let mut styles = if need_styles {
        Vec::with_capacity(len)
    } else {
        Vec::new()
    };

    for i in 0..len {
        starts.push(u16s.len() as u32);
        let obj: Object = runs_arr
            .get(i as u32)?
            .ok_or_else(|| Error::from_reason("missing run object"))?;
        let text: String = obj.get("text")?.unwrap_or_default();
        if text.is_ascii() {
            u16s.extend(text.as_bytes().iter().map(|&b| b as u16));
        } else {
            u16s.extend(text.encode_utf16());
        }
        if need_styles {
            styles.push(read_run_style(&obj)?);
        }
    }
    Ok((u16s, starts, styles))
}

#[napi(js_name = "paragraphChunks", catch_unwind)]
pub fn paragraph_chunks<'a>(
    env: &'a Env,
    left_runs: Array<'a>,
    right_runs: Array<'a>,
    granularity: String,
    rules: Object<'a>,
) -> Result<Array<'a>> {
    let ignore_whitespace: bool = rules.get("ignoreWhitespace")?.unwrap_or(false);
    let ignore_case: bool = rules.get("ignoreCase")?.unwrap_or(false);
    let ignore_formatting: bool = rules.get("ignoreFormatting")?.unwrap_or(false);
    let char_mode = granularity == "char";

    let need_styles = !ignore_formatting;
    let (left_u16, left_starts, left_styles) = read_runs(&left_runs, need_styles)?;
    let (right_u16, right_starts, right_styles) = read_runs(&right_runs, need_styles)?;

    let mut intern: HashMap<NormKey, u32> = HashMap::new();
    let mut next_id = 0u32;

    let left_tokens = tokenize_utf16(
        &left_u16,
        char_mode,
        ignore_whitespace,
        ignore_case,
        &mut intern,
        &mut next_id,
    );
    let right_tokens = tokenize_utf16(
        &right_u16,
        char_mode,
        ignore_whitespace,
        ignore_case,
        &mut intern,
        &mut next_id,
    );

    let pairs = lcs_pairs_tokens(&left_tokens, &right_tokens);

    let mut chunks: Vec<Chunk> = Vec::with_capacity(pairs.len() + 8);
    let mut keep_left: Option<[u32; 2]> = None;
    let mut keep_right: Option<[u32; 2]> = None;

    let flush = |chunks: &mut Vec<Chunk>, kl: &mut Option<[u32; 2]>, kr: &mut Option<[u32; 2]>| {
        if let (Some(l), Some(r)) = (*kl, *kr) {
            push_merged(chunks, Chunk::Keep(l, r));
        }
        *kl = None;
        *kr = None;
    };

    let same_single_style = need_styles
        && left_styles.len() == 1
        && right_styles.len() == 1
        && left_styles[0] == right_styles[0];

    let handle_del = |tok: &Tok,
                      chunks: &mut Vec<Chunk>,
                      kl: &mut Option<[u32; 2]>,
                      kr: &mut Option<[u32; 2]>| {
        if ignore_whitespace && tok.is_ws {
            return;
        }
        flush(chunks, kl, kr);
        push_merged(chunks, Chunk::Del([tok.start, tok.end]));
    };

    let handle_ins = |tok: &Tok,
                      chunks: &mut Vec<Chunk>,
                      kl: &mut Option<[u32; 2]>,
                      kr: &mut Option<[u32; 2]>| {
        if ignore_whitespace && tok.is_ws {
            return;
        }
        flush(chunks, kl, kr);
        push_merged(chunks, Chunk::Ins([tok.start, tok.end]));
    };

    let mut li = 0usize;
    let mut ri = 0usize;
    for (l, r) in pairs {
        while li < l {
            handle_del(&left_tokens[li], &mut chunks, &mut keep_left, &mut keep_right);
            li += 1;
        }
        while ri < r {
            handle_ins(&right_tokens[ri], &mut chunks, &mut keep_left, &mut keep_right);
            ri += 1;
        }
        let lt = &left_tokens[l];
        let rt = &right_tokens[r];
        let styled = if !need_styles || same_single_style {
            false
        } else {
            let ls = run_index_at(&left_starts, lt.start).and_then(|idx| left_styles.get(idx));
            let rs = run_index_at(&right_starts, rt.start).and_then(|idx| right_styles.get(idx));
            ls != rs
        };
        if styled {
            flush(&mut chunks, &mut keep_left, &mut keep_right);
            push_merged(&mut chunks, Chunk::Del([lt.start, lt.end]));
            push_merged(&mut chunks, Chunk::Ins([rt.start, rt.end]));
        } else if let (Some(kl), Some(kr)) = (keep_left, keep_right) {
            keep_left = Some([kl[0], lt.end]);
            keep_right = Some([kr[0], rt.end]);
        } else {
            keep_left = Some([lt.start, lt.end]);
            keep_right = Some([rt.start, rt.end]);
        }
        li = l + 1;
        ri = r + 1;
    }
    while li < left_tokens.len() {
        handle_del(&left_tokens[li], &mut chunks, &mut keep_left, &mut keep_right);
        li += 1;
    }
    while ri < right_tokens.len() {
        handle_ins(&right_tokens[ri], &mut chunks, &mut keep_left, &mut keep_right);
        ri += 1;
    }
    flush(&mut chunks, &mut keep_left, &mut keep_right);

    let mut out = env.create_array(chunks.len() as u32)?;
    for (idx, c) in chunks.into_iter().enumerate() {
        let mut obj = Object::new(env)?;
        match c {
            Chunk::Keep(l, r) => {
                obj.set("kind", "keep")?;
                let mut la = env.create_array(2)?;
                la.set(0, l[0])?;
                la.set(1, l[1])?;
                let mut ra = env.create_array(2)?;
                ra.set(0, r[0])?;
                ra.set(1, r[1])?;
                obj.set("left", la)?;
                obj.set("right", ra)?;
            }
            Chunk::Del(l) => {
                obj.set("kind", "del")?;
                let mut la = env.create_array(2)?;
                la.set(0, l[0])?;
                la.set(1, l[1])?;
                obj.set("left", la)?;
            }
            Chunk::Ins(r) => {
                obj.set("kind", "ins")?;
                let mut ra = env.create_array(2)?;
                ra.set(0, r[0])?;
                ra.set(1, r[1])?;
                obj.set("right", ra)?;
            }
        }
        out.set(idx as u32, obj)?;
    }
    Ok(out)
}
