# ⚡ ieumoffice: 1.4× faster

Measured 2026-12-01 on 12th Gen Intel(R) Core(TM) i7-1255U (12 logical CPUs), Linux x86_64.

`node scripts/fast-anything-workload.ts` went from **8.88s** to **6.27s** (median of 5 rounds, each running the original twice and Rust once in rotated order; middle half of the rounds 1.2–1.6×).

- CPU time 1.4×: **12.87s** → **9.52s** (user + system, the app and the processes it waits for)
- A/A control, the original against itself in the same rounds: +2.3% (middle half -1.4% to +11.9%); the Rust ports' change is clearly beyond that

![fast-anything report](../assets/report.svg)

| function | per call | checked against |
|---|---|---|
| `packages.docx-engine.src.compare.alignUnits` | **9.6×** (156.4ms → 16.2ms) | 48/48 recorded real calls |
| `packages.docx-engine.src.compare.paragraphChunks` | **1.6×** (195.0µs → 124.5µs) | 800/800 recorded real calls |
| `packages.docx-engine.src.xml-namespaces.bindUnboundPrefixes` | **4.3×** (20.6ms → 4.8ms) | 238/238 recorded real calls |

## How the ports were chosen

The last scan profiled `node scripts/fast-anything-workload.ts`, which took **10.09s** under the profiler against **8.88s** without it (the original's median above): profiling made it run 1.1× as long. Shares are of that profiled run (`total` includes callees; `self` is the function's own body). They are not direct ratios: the profiler slows some code more than the rest, so a share isn't the part of the original's time a port can save.

| # | function | total | self | calls | outcome |
|---|---|---|---|---|---|
| 1 | `packages.docx-engine.src.compare.compareBlocks` | 35.4% | 0.5% | - | portable, not ported |
| 2 | `packages.docx-engine.src.compare.alignUnits` | 26.1% | 0.1% | - | ported and enabled |
| 3 | `packages.docx-engine.src.compare.paragraphChunks` | 8.4% | 1.0% | - | ported and enabled |
| 4 | `packages.docx-engine.src.xml-namespaces.bindUnboundPrefixes` | 5.5% | 0.1% | - | ported and enabled |
| 5 | `packages.pptx-engine.src.index.parseSlideFromArchive` | 5.3% | 0.1% | - | portable, not ported |
| 6 | `packages.docx-engine.src.generate.generateParagraphXml` | 4.8% | 0.1% | - | portable, not ported |
| 7 | `packages.docx-engine.src.resource-cleanup.referencedRelationshipIds` | 2.9% | 0.5% | - | portable, not ported |
| 8 | `packages.docx-engine.src.parse.buildTextParagraph` | 2.0% | 0.1% | - | portable, not ported |

32 more functions from the scan ranked lower.

The original code stays in place: set `FAST_ANYTHING_DISABLE=1` to run it, or `fast-anything disable <id>` to remove the switch.

<sub>Made with [fast-anything](https://github.com/EL4CTEO/fast-anything)</sub>
