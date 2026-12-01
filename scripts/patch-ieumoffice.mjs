import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const targetRoot = resolve(process.argv[2] ?? process.cwd())

function makeShim({ id, fnName, libName }) {
  const start = `// >>> ieumoffice-rust: ${id} >>>`
  const end = `// <<< ieumoffice-rust: ${id} <<<`
  const block = [
    start,
    `if (typeof process !== 'undefined' && !process.env?.FAST_ANYTHING_DISABLE && typeof process.getBuiltinModule === 'function') {`,
    `  try {`,
    `    const req = process.getBuiltinModule('node:module').createRequire(import.meta.url)`,
    `    const pathMod = process.getBuiltinModule('node:path')`,
    `    const resPath = (process as unknown as { resourcesPath?: string }).resourcesPath`,
    `    let addon: Record<string, unknown> | undefined`,
    `    if (resPath) {`,
    `      try {`,
    `        addon = req(pathMod.join(resPath, 'fast-anything', '${libName}.node'))`,
    `      } catch {`,
    `        addon = req('../../../.fast/lib/${libName}.node')`,
    `      }`,
    `    } else {`,
    `      addon = req('../../../.fast/lib/${libName}.node')`,
    `    }`,
    `    if (typeof addon?.${fnName} === 'function') {`,
    `      // @ts-expect-error fast-anything native binding swap`,
    `      ${fnName} = addon.${fnName}`,
    `    }`,
    `  } catch {}`,
    `}`,
    end,
  ].join('\n')
  return { start, end, block }
}

function upsertBlock(filePath, startMarker, endMarker, newBlock) {
  const src = readFileSync(filePath, 'utf8')
  const startIdx = src.indexOf(startMarker)
  const endIdx = src.indexOf(endMarker)
  let next
  if (startIdx >= 0 && endIdx > startIdx) {
    next = src.slice(0, startIdx) + newBlock + src.slice(endIdx + endMarker.length)
  } else {
    next = src.trimEnd() + '\n\n' + newBlock + '\n'
  }
  writeFileSync(filePath, next, 'utf8')
}

const comparePath = join(targetRoot, 'packages/docx-engine/src/compare.ts')
const xmlNsPath = join(targetRoot, 'packages/docx-engine/src/xml-namespaces.ts')
const builderPath = join(targetRoot, 'apps/shell/electron-builder.cjs')

for (const p of [comparePath, xmlNsPath, builderPath]) {
  if (!existsSync(p)) {
    throw new Error(`Expected file missing: ${p}`)
  }
}

const alignShim = makeShim({
  id: 'packages.docx-engine.src.compare.alignUnits',
  fnName: 'alignUnits',
  libName: 'fa_packages_docx_engine_src_compare_alignunits',
})
upsertBlock(comparePath, alignShim.start, alignShim.end, alignShim.block)

const chunksShim = makeShim({
  id: 'packages.docx-engine.src.compare.paragraphChunks',
  fnName: 'paragraphChunks',
  libName: 'fa_packages_docx_engine_src_compare_paragraphchunks',
})
upsertBlock(comparePath, chunksShim.start, chunksShim.end, chunksShim.block)

const nsShim = makeShim({
  id: 'packages.docx-engine.src.xml-namespaces.bindUnboundPrefixes',
  fnName: 'bindUnboundPrefixes',
  libName: 'fa_packages_docx_engine_src_xml_namespaces_bindunboundprefixes',
})
upsertBlock(xmlNsPath, nsShim.start, nsShim.end, nsShim.block)

const builderStart = '// >>> ieumoffice-rust: electron-builder >>>'
const builderEnd = '// <<< ieumoffice-rust: electron-builder <<<'
const builderPatch = [
  builderStart,
  `config.extraResources.push({`,
  `  from: '../../.fast/lib',`,
  `  to: 'fast-anything',`,
  `  filter: ['*.node'],`,
  `})`,
  `config.publish = [`,
  `  {`,
  `    provider: 'github',`,
  `    owner: 'yazzang-homelab',`,
  `    repo: 'ieumoffice-rust',`,
  `  },`,
  `]`,
  builderEnd,
].join('\n')

const builderSrc = readFileSync(builderPath, 'utf8')
const bStartIdx = builderSrc.indexOf(builderStart)
const bEndIdx = builderSrc.indexOf(builderEnd)
let nextBuilder
if (bStartIdx >= 0 && bEndIdx > bStartIdx) {
  nextBuilder =
    builderSrc.slice(0, bStartIdx) + builderPatch + builderSrc.slice(bEndIdx + builderEnd.length)
} else {
  const exportNeedle = 'module.exports = config'
  const exportIdx = builderSrc.lastIndexOf(exportNeedle)
  if (exportIdx < 0) {
    throw new Error(`Could not locate "${exportNeedle}" in ${builderPath}`)
  }
  nextBuilder =
    builderSrc.slice(0, exportIdx) +
    builderPatch +
    '\n\n' +
    builderSrc.slice(exportIdx)
}
writeFileSync(builderPath, nextBuilder, 'utf8')

console.log(`Patched IeumOffice checkout at ${targetRoot}`)
