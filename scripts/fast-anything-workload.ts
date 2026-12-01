import { readdirSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseDocx, saveDocx, compareDocuments } from '../packages/docx-engine/src/index.ts'
import { buildDocx } from '../packages/docx-engine/tests/helpers/build-docx.ts'
import { openPptx } from '../packages/pptx-engine/src/index.ts'
import { buildRenderSlide } from '../packages/pptx-render/src/index.ts'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')

function buildReportPair(): Promise<[Uint8Array, Uint8Array]> {
  const sections = 8
  const parasPerSection = 30
  const leftParas: string[] = []
  const rightParas: string[] = []

  const esc = (s: string) =>
    s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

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
        leftParas.push(`<w:p><w:r><w:t>${esc(baseText + ' Original baseline draft v1 with detailed metrics and audit notes.')}</w:t></w:r></w:p>`)
        rightParas.push(
          `<w:p><w:r><w:t>${esc(baseText.replace('performance', 'throughput and latency') + ' Updated benchmark revision v2 with verified native execution results.')}</w:t></w:r></w:p>`,
        )
      } else if (p % 7 === 0) {
        leftParas.push(
          `<w:p><w:r><w:t>${esc(`Legacy notice ${s}.${p}: deprecated synchronous buffer allocation in renderer.`)}</w:t></w:r></w:p>`,
        )
        rightParas.push(
          `<w:p><w:r><w:t>${esc(`New telemetry ${s}.${p}: streaming native sidecar pipeline with bounded memory.`)}</w:t></w:r></w:p>`,
        )
      } else if (p >= 5 && p <= 24) {
        // Larger unanchored edited region so pairRegion/similarity/lcsPairs do real work
        leftParas.push(
          `<w:p><w:r><w:t>${esc(`Metric ${s}.${p}: latency=${p * 12}ms, throughput=${1000 - p * 15} ops/s across worker pool in stage ${s}.`)}</w:t></w:r></w:p>`,
        )
        rightParas.push(
          `<w:p><w:r><w:t>${esc(`Metric ${s}.${p}: latency=${p * 9}ms, throughput=${1250 - p * 12} ops/s across native pool in stage ${s}.`)}</w:t></w:r></w:p>`,
        )
      } else {
        const unchanged = `<w:p><w:r><w:t>${esc(baseText)}</w:t></w:r></w:p>`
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

async function main() {
  const genDir = join(root, 'fixtures/generated')
  const hwpFixDir = join(root, 'packages/docx2hwp/tests/fixtures')
  const docxPaths = [
    ...readdirSync(genDir)
      .sort()
      .filter((n) => n.endsWith('.docx'))
      .map((n) => join(genDir, n)),
    ...readdirSync(hwpFixDir)
      .sort()
      .filter((n) => n.endsWith('.docx'))
      .map((n) => join(hwpFixDir, n)),
  ]
  const docxBuffers = docxPaths.map((p) => new Uint8Array(readFileSync(p)))

  const pptxDir = join(root, 'packages/pptx-engine/tests/fixtures')
  const pptxBuffers = readdirSync(pptxDir)
    .sort()
    .filter((n) => n.endsWith('.pptx'))
    .map((n) => new Uint8Array(readFileSync(join(pptxDir, n))))

  const [reportV1Bytes, reportV2Bytes] = await buildReportPair()
  const reportV1 = await parseDocx(reportV1Bytes)
  const reportV2 = await parseDocx(reportV2Bytes)

  let totalBlocks = 0
  let totalNodes = 0

  for (let r = 0; r < 15; r++) {
    const cmp = await compareDocuments(reportV1, reportV2, { date: '2026-01-01T00:00:00Z' })
    totalBlocks +=
      cmp.summary.changedParagraphs + cmp.summary.insertions + cmp.summary.deletions
  }

  for (const buf of docxBuffers) {
    const doc = await parseDocx(buf)
    totalBlocks += doc.blocks.length
    const saved = await saveDocx(doc, [{ kind: 'original', docxIndex: 0 }])
    totalBlocks += saved.byteLength > 0 ? 1 : 0
  }

  for (let r = 0; r < 2; r++) {
    for (const buf of pptxBuffers) {
      const { deck } = await openPptx(buf)
      for (const slide of deck.slides) {
        const rs = buildRenderSlide(slide, deck.size, { fitWidthPx: 1280 })
        totalNodes += rs.nodes.length
      }
    }
  }

  console.log(`Workload ok: docx=${docxBuffers.length}, pptx=${pptxBuffers.length}, acc=${totalBlocks}, nodes=${totalNodes}`)
}

main().catch((err) => {
  console.error(err)
  process.exit(1)
})
