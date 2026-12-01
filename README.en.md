# IeumOffice Rust Bottleneck Ports (`fast-anything`)

[한국어](README.md) · **English**

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.100.1-f74c00.svg?logo=rust)](https://www.rust-lang.org/)
[![Node.js](https://img.shields.io/badge/Node.js-22.23.5-339933.svg?logo=node.js)](https://nodejs.org/)
[![fast-anything](https://img.shields.io/badge/profiled%20with-fast--anything%20v0.9.1-ff6b00.svg)](https://github.com/EL4CTEO/fast-anything)
[![Upstream](https://img.shields.io/badge/upstream-pblsketch%2Fieumoffice-444444.svg)](https://github.com/pblsketch/ieumoffice)

> *"Don't rewrite it in Rust. Rewrite the 5% that's slow."*

This repository documents V8 CPU profiling and targeted Rust (`napi-rs`) bottleneck optimizations for **[IeumOffice](https://github.com/pblsketch/ieumoffice)** (based on commit `d85ea65`) using **[`fast-anything`](https://github.com/EL4CTEO/fast-anything)** — complete with proof-driven call-replay verification, deterministic before/after benchmarks, and five standalone pure-TypeScript upstream PRs.

![fast-anything report](assets/report.svg)

---

## Downloads (Releases: Windows / Linux / macOS)

[**Download Latest Release (GitHub Releases)**](https://github.com/yazzang-homelab/ieumoffice-rust/releases/latest)

Every desktop installer bundles the 3 verified Rust (`napi-rs`) `.node` native addons inside `resources/fast-anything/` out of the box.

| Platform | Desktop Installers | Standalone Addons Archive |
|---|---|---|
| **Windows (x64)** | `IeumOffice-Setup-*.exe` (NSIS installer) | `ieumoffice-rust-addons-win32-x64.zip` |
| **Linux (x64)** | `IeumOffice-*.AppImage`, `ieumoffice_*_amd64.deb`, `ieumoffice-*.x86_64.rpm` | `ieumoffice-rust-addons-linux-x64.tar.gz` |
| **macOS (Apple Silicon)** | `IeumOffice-*-arm64.dmg` | `ieumoffice-rust-addons-darwin-universal.tar.gz` |
| **macOS (Intel x64)** | `IeumOffice-*-x64.dmg` | `ieumoffice-rust-addons-darwin-universal.tar.gz` |
| **Checksums** | `SHA256SUMS.txt` | — |

> **macOS note**: Installers are ad-hoc signed and unnotarized (matching upstream). On first launch, right-click → **Open** (or **System Settings → Privacy & Security → Open Anyway**), or run `xattr -cr /Applications/IeumOffice.app`.  
> **Rollback**: Set `FAST_ANYTHING_DISABLE=1` at launch to bypass the bundled Rust addons and fall back to original JavaScript.

---

## 1. End-to-End Workload Benchmark (`fast-anything bench`)

- **Workload**: [`scripts/fast-anything-workload.ts`](scripts/fast-anything-workload.ts) — parses and saves real `.docx` / `.pptx` fixtures, builds slide render trees, and runs 15 rounds of Korean + English multi-section `compareDocuments` with a fixed timestamp and deterministic output counters.
- **Methodology**: 5 rotated rounds (each running original JavaScript twice and Rust once, verifying identical stdout across JS and Rust).

| Metric | Before (Original JS) | After (Rust Ports) | Speedup |
|---|---:|---:|---:|
| **Wall Time (median)** | **8.88s** | **6.27s** | **1.4×** (IQR 1.2–1.6×) |
| **CPU Time (user + sys)** | **12.87s** | **9.52s** | **1.4×** |
| **A/A Noise Control** | +2.3% (IQR -1.4% to +11.9%) | — | Signal clearly exceeds noise |

Full generated report: [`benchmarks/fast-anything-report.md`](benchmarks/fast-anything-report.md)

---

## 2. Scenario Benchmarks (`bench-scenarios.ts`)

Measured with [`scripts/bench-scenarios.ts`](scripts/bench-scenarios.ts) in isolated child processes (1 warmup + 7 alternating rounds comparing `FAST_ANYTHING_DISABLE=1` vs Rust enabled, with SHA-256 output checksum verification on every run).

| Scenario | Checksum Match | Before JS (median) | After Rust (median) | Speedup |
|---|:---:|---:|---:|---:|
| **Large DOCX Redline Compare** (`600 paras × 4`) | `11344` ✓ | 1096.17ms | **533.10ms** | **2.06×** |
| **OOXML Namespace Repair** (`bindUnboundPrefixes`, `900 blocks × 60`) | `15209520:891afc28f3a44507` ✓ | 1606.73ms | **447.13ms** | **3.59×** |
| **Mixed DOCX + PPTX Engine Pipeline** | `4041:26` ✓ | 2769.41ms | **2436.08ms** | **1.14×** |
| **Medium DOCX Redline Compare** (`248 paras × 10`) | `13560` ✓ | 570.56ms | 595.97ms | 0.96×* |

> \* **Note on Medium DOCX Compare (`0.96×`)**: Inside `compareDocuments()`, `saveDocx` (JSZip compression + XML serialization) dominates runtime, and at 248 paragraphs N-API object marshaling offsets the `alignUnits` win. On larger documents with wider unanchored edit regions (**600 paragraphs**), Rust `alignUnits` dominates and yields a **2.06×** end-to-end speedup. Raw data: [`benchmarks/results.json`](benchmarks/results.json).

---

## 3. Per-Function Verification & Microbenchmarks (`fast-anything verify`)

| Function (Upstream Source) | Rust Crate | Verification Cases | Before (JS) | After (Rust) | Per-Call Speedup |
|---|---|---|---:|---:|---:|
| `alignUnits` (`packages/docx-engine/src/compare.ts`) | [`ports/align-units`](ports/align-units) | **48/48** (12 recorded + 3 held out + 8 edge + 25 derived) | 156.4ms | **16.2ms** | **9.6×** |
| `bindUnboundPrefixes` (`packages/docx-engine/src/xml-namespaces.ts`) | [`ports/bind-unbound-prefixes`](ports/bind-unbound-prefixes) | **238/238** (21 recorded + 5 held out + 12 edge + 200 derived) | 20.6ms | **4.8ms** | **4.3×** |
| `paragraphChunks` (`packages/docx-engine/src/compare.ts`) | [`ports/paragraph-chunks`](ports/paragraph-chunks) | **800/800** (400 recorded + 100 held out + 100 edge + 200 derived) | 195.0µs | **124.5µs** | **1.6×** |

### Key Optimizations
- **`alignUnits` (`9.6×`)**:
  - Uses `napi::bindgen_prelude::Array` / `Object` to read only `.text` and pass original JS `Unit` object references straight into the output array, avoiding `serde_json` serialization of large `Block` subtrees.
  - Pre-tokenizes paragraphs once per `pairRegion` call into `u32` token IDs, prunes impossible pairs early via the `PAIR_THRESHOLD` (`0.6`) length-ratio upper bound, trims common prefixes/suffixes, and runs two-row $O(\min(L, R))$ LCS DP.
- **`bindUnboundPrefixes` (`4.3×`)**:
  - Eliminates full-string `xml.replace(PROLOG, ...)` copies and 40+ repeated prefix `includes()` scans, using a single byte-level XML scanner with $O(1)$ UTF-8 lead-byte checks for JS whitespace (`3.59×` faster on 900-block Korean/English OOXML).
- **`paragraphChunks` (`1.6×`)**:
  - Preserves exact JavaScript UTF-16 code-unit offsets (including surrogate pairs), interns normalized tokens into `u32` IDs prior to LCS, and replaces per-token `JSON.stringify` of 19 style fields with once-per-run `RunStyle` comparison.

---

## 4. Upstream Pure-TypeScript PRs (`pblsketch/ieumoffice`)

To benefit upstream IeumOffice without adding native binary dependencies, five independent pure-TypeScript optimization PRs derived from the same V8 profile were submitted to [`pblsketch/ieumoffice`](https://github.com/pblsketch/ieumoffice):

| PR | Target File | Optimization Summary |
|---|---|---|
| [#714](https://github.com/pblsketch/ieumoffice/pull/714) | `packages/docx-engine/src/compare.ts` | Pre-tokenize into interned IDs, length-ratio pruning, and two-row LCS + flat TypedArrays in `pairRegion` |
| [#715](https://github.com/pblsketch/ieumoffice/pull/715) | `packages/docx-engine/src/compare.ts` | Intern normalized tokens, trim common prefix, and cache run styles in `paragraphChunks` |
| [#716](https://github.com/pblsketch/ieumoffice/pull/716) | `packages/docx-engine/src/xml-namespaces.ts` | Avoid full-string prolog copy in `rootOf` and use $O(1)$ scope refcounting in `bindUnboundPrefixes` |
| [#717](https://github.com/pblsketch/ieumoffice/pull/717) | `packages/docx-engine/src/resource-cleanup.ts` | Fast-path strings without `&` in `decodeXmlEntities` and pre-filter attributes in `referencedRelationshipIds` |
| [#718](https://github.com/pblsketch/ieumoffice/pull/718) | `packages/docx-engine/src/xml-utils.ts` | Replace `Object.keys().find()` and `Array.find()` closure allocations in `nameOf` / `findChild` |

---

## 5. Compatibility & Test Verification

All checks on `@genoffice/docx-engine` passed:
- `npm run test -w @genoffice/docx-engine` (Rust ports enabled): **232 test files / 2,370 passed** (1 skipped)
- `FAST_ANYTHING_DISABLE=1 npx --workspace=@genoffice/docx-engine vitest run tests/compare.test.ts tests/xml-namespaces.test.ts`: **31/31 passed**
- `npm run typecheck -w @genoffice/docx-engine`: **0 errors**
- `npm run build -w @genoffice/cli` and Electron `@genoffice/docs` / `@genoffice/shell` builds succeeded

---

## 6. Reproducing & Applying to a Local IeumOffice Checkout

### Prerequisites
- **Node.js `>= 22.12.0`** (tested on `v22.23.5`)
- **Rust toolchain** (`cargo` supporting edition 2024 — tested on `rustc 1.100.1`)
- **`fast-anything` CLI** (`v0.9.1+`)

### Build & Install `.node` Addons
```bash
git clone https://github.com/yazzang-homelab/ieumoffice-rust.git
cd ieumoffice-rust

# Builds all 3 napi-rs crates in release mode and installs into <ieumoffice>/.fast/lib/*.node
./scripts/apply-to-ieumoffice.sh /path/to/ieumoffice
```

Run scenario benchmarks with Node 22 native TypeScript resolution:
```bash
cd /path/to/ieumoffice
export IEUMOFFICE_ROOT="$PWD"
export NODE_OPTIONS="--import /path/to/ieumoffice-rust/scripts/ts-resolve-register.mjs"

node /path/to/ieumoffice-rust/scripts/bench-scenarios.ts
```

Bypass Rust ports for any single run:
```bash
FAST_ANYTHING_DISABLE=1 node ...
```

---

## 7. Environment & License

- **Hardware / OS**: 12th Gen Intel(R) Core(TM) i7-1255U (12 logical CPUs), Linux x86_64 (Debian 13 trixie)
- **Toolchain**: Node.js `v22.23.5`, Rust `1.100.1`, `fast-anything` `v0.9.1`, `napi-rs` `v3`
- **Upstream base**: `pblsketch/ieumoffice` @ `d85ea65`
- **License**: [Apache-2.0](LICENSE) · Third-party notices: [NOTICE](NOTICE)
