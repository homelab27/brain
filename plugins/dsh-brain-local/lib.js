/** Utilidades puras del plugin dsh-brain-local. */

import { randomUUID } from 'node:crypto'
import { existsSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { basename, dirname, isAbsolute, join, relative, resolve } from 'node:path'

/** Kind del MessageSource propio (MessageSourceMap es extensible). */
export const SOURCE_KIND = 'dsh-brain-local'

/** Tras este número de turnos sin escritura en Brain también se recuerda guardar. */
export const MIN_TURNS = 3

export const DEFAULT_CONFIG = Object.freeze({
  enabled: true,
  budget: 3000,
  timeoutMs: 15000,
  reminder: true,
  binary: 'brain',
})

export const REMINDER_TEXT =
  'Brain: no detecto escritura en Brain en esta sesión. Si hubo una decisión, hallazgo, corrección o hecho durable, guárdalo ahora con brain_remember, brain_decision, brain_discovery, brain_correction, brain_update o editando la página markdown, y cierra con brain_session_summary. Si no hay nada durable que guardar, responde «nada que guardar» y termina.'

/** Tools MCP de escritura de Brain (con o sin prefijo `mcp__<server>__`). */
export const BRAIN_WRITE_TOOLS = Object.freeze([
  'brain_remember',
  'brain_decision',
  'brain_discovery',
  'brain_correction',
  'brain_update',
  'brain_session_summary',
])

/** Tools nativas de DSH que modifican ficheros. */
export const CHANGE_TOOLS = Object.freeze(['write', 'edit', 'apply_patch'])

const SLUG_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/

export function normalizeConfig(raw = {}) {
  const input = raw && typeof raw === 'object' ? raw : {}
  const positiveInt = (value, fallback) => (Number.isInteger(value) && value > 0 ? value : fallback)
  const optionalString = (value) => (typeof value === 'string' && value.trim() ? value.trim() : undefined)
  return {
    enabled: input.enabled !== false,
    budget: positiveInt(input.budget, DEFAULT_CONFIG.budget),
    timeoutMs: positiveInt(input.timeoutMs, DEFAULT_CONFIG.timeoutMs),
    reminder: input.reminder !== false,
    binary: optionalString(input.binary) ?? DEFAULT_CONFIG.binary,
    slug: optionalString(input.slug)?.toLowerCase(),
    brainHome: optionalString(input.brainHome),
  }
}

export function expandHome(value) {
  if (value === '~') return homedir()
  if (value.startsWith('~/')) return join(homedir(), value.slice(2))
  return value
}

export function resolveBrainHome(config = {}) {
  if (config.brainHome) return resolve(expandHome(config.brainHome))
  if (process.env.BRAIN_HOME) return resolve(expandHome(process.env.BRAIN_HOME))
  return join(homedir(), '.brain')
}

export function brainDirectory(config, slug) {
  return join(resolveBrainHome(config), 'brains', slug)
}

/**
 * Lee BRAIN_USE / BRAIN_SLUG de un AGENTS.md.
 * Devuelve null si el proyecto no declara BRAIN_USE: local.
 */
export function parseBrainDirectives(text) {
  let use
  let slug
  for (const raw of String(text ?? '').split(/\r?\n/)) {
    const line = raw
      .replace(/^\s*(?:[-*+]|\d+[.)])\s+/, '')
      .replace(/[*`]/g, '')
      .trim()
    const useMatch = /^BRAIN_USE\s*:\s*(.*)$/i.exec(line)
    if (useMatch) {
      use = useMatch[1].trim().toLowerCase()
      continue
    }
    const slugMatch = /^BRAIN_SLUG\s*:\s*(.*)$/i.exec(line)
    if (slugMatch) slug = slugMatch[1].trim().toLowerCase()
  }
  if (use !== 'local') return null
  if (slug !== undefined && !SLUG_RE.test(slug)) slug = undefined
  return { use: 'local', slug }
}

export function slugify(value) {
  return String(value ?? '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
}

/** Raíz del workspace: directorio más cercano con .git; si no, el propio cwd. */
export function findWorkspaceRoot(cwd) {
  let dir = resolve(cwd)
  for (;;) {
    if (existsSync(join(dir, '.git'))) return dir
    const parent = dirname(dir)
    if (parent === dir) return resolve(cwd)
    dir = parent
  }
}

/** AGENTS.md más cercano subiendo desde cwd. */
export async function findAgentsInstructions(cwd) {
  let dir = resolve(cwd)
  for (;;) {
    const path = join(dir, 'AGENTS.md')
    try {
      const text = await readFile(path, 'utf8')
      return { path, text }
    } catch (error) {
      if (error?.code !== 'ENOENT' && error?.code !== 'EISDIR') throw error
    }
    // La búsqueda no sale de la raíz del workspace.
    if (existsSync(join(dir, '.git'))) return null
    const parent = dirname(dir)
    if (parent === dir) return null
    dir = parent
  }
}

/**
 * Resuelve el Brain local aplicable a un cwd.
 * Sin BRAIN_USE: local no devuelve nada; el slug sale de config, del AGENTS.md
 * o, en último caso, del nombre del workspace.
 */
export async function resolveBrainTarget(cwd, options = {}) {
  const instructions = await findAgentsInstructions(cwd)
  if (!instructions) return null
  const directives = parseBrainDirectives(instructions.text)
  if (!directives) return null
  const slug = options.slug || directives.slug || slugify(basename(findWorkspaceRoot(cwd)))
  if (!slug || !SLUG_RE.test(slug)) return null
  return { slug, agentsPath: instructions.path }
}

/** Mensaje de usuario inmutable con el source propio del plugin. */
export function createBrainMessage(text) {
  const block = Object.freeze({ type: 'text', text })
  return Object.freeze({
    id: randomUUID(),
    role: 'user',
    content: Object.freeze([block]),
    source: Object.freeze({ kind: SOURCE_KIND }),
  })
}

export function toolShortName(name) {
  if (typeof name !== 'string') return ''
  const index = name.lastIndexOf('__')
  return index === -1 ? name : name.slice(index + 2)
}

export function isBrainWriteTool(name) {
  return BRAIN_WRITE_TOOLS.includes(toolShortName(name))
}

export function isChangeTool(name) {
  return CHANGE_TOOLS.includes(name)
}

export function pathInside(parent, child) {
  const root = resolve(parent)
  const candidate = resolve(child)
  const rel = relative(root, candidate)
  return rel === '' || (rel !== '' && !rel.startsWith('..') && !isAbsolute(rel))
}

/** Devuelve los paths tocados por un input de la tool apply_patch. */
export function patchTouchedPaths(input) {
  if (typeof input !== 'string') return []
  const paths = new Set()
  for (const line of input.split(/\r?\n/)) {
    const fileMatch = /^\*\*\* (?:Add|Update|Delete) File:\s*(.+?)\s*$/.exec(line)
    if (fileMatch) paths.add(fileMatch[1])
    const moveMatch = /^\*\*\* Move to:\s*(.+?)\s*$/.exec(line)
    if (moveMatch) paths.add(moveMatch[1])
  }
  return [...paths]
}

/**
 * ¿La ejecución tocó Brain (tool de escritura Brain, edición de un fichero
 * bajo ~/.brain/brains/<slug>/ o shell que llama a un subcomando de escritura)?
 */
export function observesBrainWrite(exec, state) {
  if (!exec || typeof exec.name !== 'string' || !state) return false
  if (isBrainWriteTool(exec.name)) return true

  const args = exec.arguments && typeof exec.arguments === 'object' ? exec.arguments : {}
  const cwd = state.cwd || process.cwd()
  const brainDir = state.brainDir

  if (exec.name === 'write' || exec.name === 'edit') {
    const file = args.file_path
    if (typeof file === 'string' && brainDir && pathInside(brainDir, resolve(cwd, file))) return true
  }

  if (exec.name === 'apply_patch') {
    for (const path of patchTouchedPaths(args.input)) {
      if (brainDir && pathInside(brainDir, resolve(cwd, path))) return true
    }
  }

  if (exec.name === 'bash' && typeof args.command === 'string' && shellHasBrainWrite(args.command)) return true

  return false
}

/** Heurística equivalente a la del hook de Claude para `brain <subcomando> ...` en shell. */
export function shellHasBrainWrite(command) {
  for (const segment of String(command).split(/[&|;\n]/)) {
    const tokens = segment.split(/\s+/).filter(Boolean).map((token) => token.replace(/^['"]|['"]$/g, ''))
    const position = tokens.findIndex((token) => token === 'brain' || token.endsWith('/brain'))
    if (position === -1) continue
    let index = position + 1
    let subcommand
    while (index < tokens.length) {
      const token = tokens[index]
      if (token === '--brain' || token === '--home') {
        index += 2
        continue
      }
      if (token.startsWith('-')) {
        index += 1
        continue
      }
      subcommand = token
      index += 1
      break
    }
    if (['remember', 'decision', 'discovery', 'correction', 'edit', 'update'].includes(subcommand)) return true
    if (subcommand === 'session') {
      const next = tokens.slice(index).find((token) => !token.startsWith('-'))
      if (next === 'summary') return true
    }
  }
  return false
}
