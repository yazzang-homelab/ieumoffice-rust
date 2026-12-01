import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { compareDocuments, parseDocx, saveDocx } from '../packages/docx-engine/src/index.ts'
import { bindUnboundPrefixes } from '../packages/docx-engine/src/xml-namespaces.ts'
import { buildDocx } from '../packages/docx-engine/tests/helpers/build-docx.ts'
import { openPptx } from '../packages/pptx-engine/src/index.ts'
import { buildRenderSlide } from '../packages/pptx-render/src/index.ts'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const FIXED_DATE = '2026-01-01T00:00:00Z'

function escXml(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
}

function buildReportPair(
  sections: number,
  parasPerSection: number,
  unanchoredStart: number,
  unanchoredEnd: number,
): Promise<[Uint8Array, Uint8Array]> {
  const leftParas: string[] = []
  const rightParas: string[] = []

  for (let s = 1; s <= sections; s++) {
    const heading = `<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Section ${s}: Quarterly Operations and Architecture Review</w:t></w:r></w:p>`
    leftParas.push(heading)
    rightParas.push(heading)

    for (let p = 1; p <= parasPerSection; p++) {
      const baseText =
        `Paragraph ${s}.${p} documents the IeumOffice cross-format pipeline performance, ` +
        `including DOCX parsing, OOXML property inheritance, HWP conversion fidelity, ` +
        `and 한글 문서 호환성 검증 결과를 요약하고 병목 구간 ${s * 10 + p}의 처리량을 평가합니다.`
      if (p % 3 === 0) {
        leftParas.push(
          `<w:p><w:r><w:t>${escXml(baseText + ' Original baseline draft v1 with detailed metrics and audit notes.')}</w:t></w:r></w:p>`,
        )
        rightParas.push(
          `<w:p><w:r><w:t>${escXml(baseText.replace('performance', 'throughput and latency') + ' Updated benchmark revision v2 with verified native execution results.')}</w:t></w:r></w:p>`,
        )
      } else if (p % 7 === 0) {
        leftParas.push(
          `<w:p><w:r><w:t>${escXml(`Legacy notice ${s}.${p}: deprecated synchronous buffer allocation in renderer.`)}</w:t></w:r></w:p>`,
        )
        rightParas.push(
          `<w:p><w:r><w:t>${escXml(`New telemetry ${s}.${p}: streaming native sidecar pipeline with bounded memory.`)}</w:t></w:r></w:p>`,
        )
      } else if (p >= unanchoredStart && p <= unanchoredEnd) {
        leftParas.push(
          `<w:p><w:r><w:t>${escXml(`Metric ${s}.${p}: latency=${p * 12}ms, throughput=${1000 - p * 15} ops/s across worker pool in stage ${s}.`)}</w:t></w:r></w:p>`,
        )
        rightParas.push(
          `<w:p><w:r><w:t>${escXml(`Metric ${s}.${p}: latency=${p * 9}ms, throughput=${1250 - p * 12} ops/s across native pool in stage ${s}.`)}</w:t></w:p>`,
        )
      } else {
        const unchanged = `<w:p><w:r><w:t>${escXml(baseText)}</w:t></w:r></w:p>`
        leftParas.push(unchanged)
        rightParas.push(unchanged)
      }
    }
  }

  return Promise.all([
    buildDocx({ bodyXml: leftParas.join('') }),
    buildDocx({ bodyXml: rightParas.join('') }),
  ])
}

function buildLargeUnboundXml(blocks: number): string {
  const chunks: string[] = [
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
    '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" mc:Ignorable="w14 wp14"><w:body>',
  ]
  for (let i = 0; i < blocks; i++) {
    chunks.push(
      `<w:p w14:paraId="0000${i.toString(16).padStart(4, '0')}"><w:r><w:t>한글 및 영문 문서 본문 블록 ${i}: IeumOffice OOXML namespace binding check.</w:t></w:r>` +
        `<w:drawing><wp:inline><a:graphic><a:graphicData><pic:pic><wps:wsp><a:prstGeom prst="rect"/></wps:wsp></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:p>`,
    )
  }
  chunks.push('</w:body></w:document>')
  return chunks.join('')
}

function hashText(s: string): string {
  return createHash('sha256').update(s).digest('hex').slice(0, 16)
}

async function runScenario(id: string): Promise<{ ms: number; checksum: string }> {
  if (id === 'docx_compare_medium') {
    const [b1, b2] = await buildReportPair(8, 30, 5, 24)
    const d1 = await parseDocx(b1)
    const d2 = await parseDocx(b2)
    let acc = 0
    const t0 = performance.now()
    for (let r = 0; r < 10; r++) {
      const cmp = await compareDocuments(d1, d2, { date: FIXED_DATE })
      acc +=
        cmp.summary.changedParagraphs * 1000 +
        cmp.summary.insertions * 10 +
        cmp.summary.deletions +
        cmp.summary.unchangedParagraphs
    }
    const ms = performance.now() - t0
    return { ms, checksum: String(acc) }
  }

  if (id === 'docx_compare_large') {
    const [b1, b2] = await buildReportPair(10, 60, 6, 48)
    const d1 = await parseDocx(b1)
    const d2 = await parseDocx(b2)
    let acc = 0
    const t0 = performance.now()
    for (let r = 0; r < 4; r++) {
      const cmp = await compareDocuments(d1, d2, { date: FIXED_DATE })
      acc +=
        cmp.summary.changedParagraphs * 1000 +
        cmp.summary.insertions * 10 +
        cmp.summary.deletions +
        cmp.summary.unchangedParagraphs
    }
    const ms = performance.now() - t0
    return { ms, checksum: String(acc) }
  }

  if (id === 'ooxml_bind_namespaces') {
    const xml = buildLargeUnboundXml(900)
    let lenSum = 0
    let lastHead = ''
    const t0 = performance.now()
    for (let i = 0; i < 60; i++) {
      const fixed = bindUnboundPrefixes(xml)
      lenSum += fixed.length
      if (i === 0) lastHead = fixed.slice(0, 512)
    }
    const ms = performance.now() - t0
    return { ms, checksum: `${lenSum}:${hashText(lastHead)}` }
  }

  if (id === 'mixed_office_pipeline') {
    const genDir = join(root, 'fixtures/generated')
    const hwpFixDir = join(root, 'packages/docx2hwp/tests/fixtures')
    const docxBuffers = [
      ...readdirSync(genDir)
        .sort()
        .filter((n) => n.endsWith('.docx'))
        .map((n) => new Uint8Array(readFileSync(join(genDir, n)))),
      ...readdirSync(hwpFixDir)
        .sort()
        .filter((n) => n.endsWith('.docx'))
        .map((n) => new Uint8Array(readFileSync(join(hwpFixDir, n)))),
    ]
    const pptxDir = join(root, 'packages/pptx-engine/tests/fixtures')
    const pptxBuffers = readdirSync(pptxDir)
      .sort()
      .filter((n) => n.endsWith('.pptx'))
      .map((n) => new Uint8Array(readFileSync(join(pptxDir, n))))

    const [b1, b2] = await buildReportPair(8, 30, 5, 24)
    const d1 = await parseDocx(b1)
    const d2 = await parseDocx(b2)

    let acc = 0
    let nodes = 0
    const t0 = performance.now()
    for (let r = 0; r < 15; r++) {
      const cmp = await compareDocuments(d1, d2, { date: FIXED_DATE })
      acc += cmp.summary.changedParagraphs + cmp.summary.insertions + cmp.summary.deletions
    }
    for (const buf of docxBuffers) {
      const doc = await parseDocx(buf)
      acc += doc.blocks.length
      const saved = await saveDocx(doc, [{ kind: 'original', docxIndex: 0 }])
      acc += saved.byteLength > 0 ? 1 : 0
    }
    for (let r = 0; r < 2; r++) {
      for (const buf of pptxBuffers) {
        const { deck } = await openPptx(buf)
        for (const slide of deck.slides) {
          const rs = buildRenderSlide(slide, deck.size, { fitWidthPx: 1280 })
          nodes += rs.nodes.length
        }
      }
    }
    const ms = performance.now() - t0
    return { ms, checksum: `${acc}:${nodes}` }
  }

  throw new Error(`Unknown scenario: ${id}`)
}

function median(values: number[]): number {
  const s = [...values].sort((a, b) => a - b)
  const mid = Math.floor(s.length / 2)
  return s.length % 2 === 1 ? s[mid]! : (s[mid - 1]! + s[mid]!) / 2
}

function runChild(id: string, disableRust: boolean): { ms: number; checksum: string } {
  const env = { ...process.env }
  if (disableRust) env.FAST_ANYTHING_DISABLE = '1'
  else delete env.FAST_ANYTHING_DISABLE
  const out = execFileSync(process.execPath, [fileURLToPath(import.meta.url), '--run', id], {
    cwd: root,
    env,
    encoding: 'utf8',
  })
  const line = out
    .trim()
    .split('\n')
    .find((l) => l.startsWith('BENCH_JSON:'))
  if (!line) throw new Error(`Missing BENCH_JSON output for ${id}: ${out}`)
  return JSON.parse(line.slice('BENCH_JSON:'.length)) as { ms: number; checksum: string }
}

interface ScenarioMeta {
  id: string
  nameEn: string
  nameKo: string
  detail: string
}

const SCENARIOS: ScenarioMeta[] = [
  {
    id: 'docx_compare_medium',
    nameEn: 'DOCX Redline Compare (248 paras × 10)',
    nameKo: 'DOCX 문서 비교 (248문단 × 10회)',
    detail: '8 sections, KO+EN text, unanchored edit blocks',
  },
  {
    id: 'docx_compare_large',
    nameEn: 'DOCX Redline Compare (600 paras × 4)',
    nameKo: '대용량 DOCX 문서 비교 (600문단 × 4회)',
    detail: '10 sections, wide unanchored edit regions (O(N^2) region pairing)',
  },
  {
    id: 'ooxml_bind_namespaces',
    nameEn: 'OOXML Namespace Repair (900 blocks × 60)',
    nameKo: 'OOXML 네임스페이스 복구 (900블록 × 60회)',
    detail: 'bindUnboundPrefixes on ~280KB WordprocessingML + DrawingML XML',
  },
  {
    id: 'mixed_office_pipeline',
    nameEn: 'Mixed DOCX + PPTX Engine Pipeline',
    nameKo: 'DOCX + PPTX 통합 오피스 파이프라인',
    detail: 'parseDocx + compareDocuments + saveDocx + openPptx + buildRenderSlide',
  },
]

async function main() {
  const runIdx = process.argv.indexOf('--run')
  if (runIdx >= 0) {
    const id = process.argv[runIdx + 1]!
    const res = await runScenario(id)
    console.log(`BENCH_JSON:${JSON.stringify(res)}`)
    return
  }

  const rounds = 7
  const results = []
  for (const sc of SCENARIOS) {
    // 1 warmup round each
    const wJs = runChild(sc.id, true)
    const wRs = runChild(sc.id, false)
    if (wJs.checksum !== wRs.checksum) {
      throw new Error(`Checksum mismatch in ${sc.id}: JS=${wJs.checksum} vs Rust=${wRs.checksum}`)
    }

    const jsTimes: number[] = []
    const rustTimes: number[] = []
    for (let r = 0; r < rounds; r++) {
      if (r % 2 === 0) {
        const js = runChild(sc.id, true)
        const rs = runChild(sc.id, false)
        if (js.checksum !== rs.checksum) {
          throw new Error(`Checksum mismatch in ${sc.id}`)
        }
        jsTimes.push(js.ms)
        rustTimes.push(rs.ms)
      } else {
        const rs = runChild(sc.id, false)
        const js = runChild(sc.id, true)
        if (js.checksum !== rs.checksum) {
          throw new Error(`Checksum mismatch in ${sc.id}`)
        }
        jsTimes.push(js.ms)
        rustTimes.push(rs.ms)
      }
    }

    const jsMed = median(jsTimes)
    const rsMed = median(rustTimes)
    const speedup = jsMed / rsMed
    results.push({
      id: sc.id,
      nameEn: sc.nameEn,
      nameKo: sc.nameKo,
      detail: sc.detail,
      rounds,
      checksum: wRs.checksum,
      jsMedianMs: Number(jsMed.toFixed(2)),
      jsMinMs: Number(Math.min(...jsTimes).toFixed(2)),
      jsMaxMs: Number(Math.max(...jsTimes).toFixed(2)),
      rustMedianMs: Number(rsMed.toFixed(2)),
      rustMinMs: Number(Math.min(...rustTimes).toFixed(2)),
      rustMaxMs: Number(Math.max(...rustTimes).toFixed(2)),
      speedup: Number(speedup.toFixed(2)),
    })
  }

  mkdirSync(join(root, '.fast'), { recursive: true })
  const payload = {
    measuredAt: new Date().toISOString(),
    node: process.version,
    platform: `${process.platform}-${process.arch}`,
    scenarios: results,
  }
  writeFileSync(join(root, '.fast/scenarios-bench.json'), JSON.stringify(payload, null, 2) + '\n')

  console.log('\n=== Scenario Benchmark Summary (7 alternating rounds, median ms) ===')
  for (const r of results) {
    console.log(
      `${r.id.padEnd(24)} JS=${r.jsMedianMs.toFixed(1)}ms  Rust=${r.rustMedianMs.toFixed(1)}ms  Speedup=${r.speedup.toFixed(2)}x  checksum=${r.checksum}`,
    )
  }
}

main().catch((err) => {
  console.error(err)
  process.exit(1)
})
