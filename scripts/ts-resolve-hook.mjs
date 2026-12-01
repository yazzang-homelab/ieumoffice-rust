import { existsSync, readFileSync, statSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { dirname, join, resolve as resolvePath } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const ROOT = resolvePath(process.env.IEUMOFFICE_ROOT ?? process.cwd())
const WORKSPACE_PREFIX = '@genoffice/'
const EXTS = ['.ts', '.mts', '.tsx', '.js', '.mjs']

function isFile(p) {
  try {
    return statSync(p).isFile()
  } catch {
    return false
  }
}

function resolveFileWithExtensions(basePath) {
  if (isFile(basePath)) return basePath
  for (const ext of EXTS) {
    if (isFile(basePath + ext)) return basePath + ext
  }
  for (const idx of ['index.ts', 'index.mts', 'index.js', 'index.mjs']) {
    const p = join(basePath, idx)
    if (isFile(p)) return p
  }
  return null
}

function resolveWorkspacePkg(specifier) {
  const rest = specifier.slice(WORKSPACE_PREFIX.length)
  const slash = rest.indexOf('/')
  const pkgName = slash < 0 ? rest : rest.slice(0, slash)
  const subpath = slash < 0 ? '.' : './' + rest.slice(slash + 1)
  const pkgDir = join(ROOT, 'packages', pkgName)
  const pkgJsonPath = join(pkgDir, 'package.json')
  if (!existsSync(pkgJsonPath)) return null

  const pkg = JSON.parse(readFileSync(pkgJsonPath, 'utf8'))
  let target = null
  const exp = pkg.exports
  if (typeof exp === 'string' && subpath === '.') {
    target = exp
  } else if (exp && typeof exp === 'object') {
    const entry = exp[subpath]
    if (typeof entry === 'string') target = entry
    else if (entry && typeof entry === 'object') {
      target = entry.import ?? entry.default ?? entry.node ?? null
    }
  }
  if (!target && subpath === '.' && typeof pkg.main === 'string') {
    target = pkg.main
  }
  if (target) {
    const hit = resolveFileWithExtensions(resolvePath(pkgDir, target))
    if (hit) return hit
  }
  return resolveFileWithExtensions(join(pkgDir, 'src', subpath === '.' ? 'index' : subpath))
}

export async function resolve(specifier, context, nextResolve) {
  if (
    specifier.startsWith('node:') ||
    specifier.startsWith('data:') ||
    specifier.endsWith('.node') ||
    specifier.endsWith('.json')
  ) {
    return nextResolve(specifier, context)
  }

  if (specifier.startsWith(WORKSPACE_PREFIX)) {
    const hit = resolveWorkspacePkg(specifier)
    if (hit) {
      return { url: pathToFileURL(hit).href, shortCircuit: true }
    }
  }

  const parentURL = context.parentURL
  if (
    parentURL &&
    parentURL.startsWith('file:') &&
    (specifier.startsWith('./') || specifier.startsWith('../') || specifier.startsWith('file:'))
  ) {
    const parentPath = fileURLToPath(parentURL)
    if (parentPath.startsWith(ROOT) && !parentPath.includes('/node_modules/')) {
      const targetPath = specifier.startsWith('file:')
        ? fileURLToPath(specifier)
        : resolvePath(dirname(parentPath), specifier)
      const hit = resolveFileWithExtensions(targetPath)
      if (hit) {
        return { url: pathToFileURL(hit).href, shortCircuit: true }
      }
    }
  }

  return nextResolve(specifier, context)
}

export async function load(url, context, nextLoad) {
  if (url.startsWith('file:') && (url.endsWith('.ts') || url.endsWith('.mts'))) {
    const filePath = fileURLToPath(url)
    if (filePath.startsWith(ROOT) && !filePath.includes('/node_modules/')) {
      const src = readFileSync(filePath, 'utf8')
      let js
      try {
        js = stripTypeScriptTypes(src, { mode: 'strip', sourceUrl: url })
      } catch {
        js = stripTypeScriptTypes(src, { mode: 'transform', sourceUrl: url })
      }
      return { format: 'module', source: js, shortCircuit: true }
    }
  }
  return nextLoad(url, context)
}
