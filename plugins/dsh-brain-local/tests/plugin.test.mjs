import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { apply } from '../index.js'
import {
  isBrainWriteTool,
  parseBrainDirectives,
  patchTouchedPaths,
  resolveBrainTarget,
  shellHasBrainWrite,
} from '../lib.js'

const LOCAL_AGENTS = '**BRAIN_USE:** local\n**BRAIN_SLUG:** brain\n'

async function makeProject(t, agentsText = LOCAL_AGENTS) {
  const dir = await mkdtemp(join(tmpdir(), 'dsh-brain-local-'))
  t.after(() => rm(dir, { recursive: true, force: true }))
  await mkdir(join(dir, '.git'))
  if (agentsText !== null) await writeFile(join(dir, 'AGENTS.md'), agentsText)
  return dir
}

function outputReader(text) {
  return { readFrom: () => ({ text, nextOffset: text.length, lossy: false }) }
}

function makeHarness({ stdout = '# Brain: Brain (brain)\n\ncontexto de prueba\n', stderr = '', exitCode = 0, config = {} } = {}) {
  const listeners = new Map()
  const spawns = []
  const warnings = []
  const ctx = {
    logger: { warn: (message) => warnings.push(message) },
    on(name, listener) {
      if (!listeners.has(name)) listeners.set(name, [])
      listeners.get(name).push(listener)
    },
    subprocess: {
      async resolveExecutable(command) {
        return `/fake/bin/${command}`
      },
      spawn(spec) {
        spawns.push(spec)
        return {
          done: Promise.resolve({ exitCode, signal: null }),
          collected: {
            stdout: outputReader(stdout),
            stderr: outputReader(stderr),
          },
        }
      },
    },
  }
  apply(ctx, config)
  return {
    listeners,
    spawns,
    warnings,
    async emit(name, ...args) {
      for (const listener of listeners.get(name) ?? []) await listener(...args)
    },
  }
}

function makeAgent(cwd, header = {}) {
  const injected = []
  const steered = []
  return {
    injected,
    steered,
    session: { header: { cwd, ...header } },
    inject(message) {
      injected.push(message)
    },
    steer(message) {
      steered.push(message)
    },
  }
}

test('parseBrainDirectives: lee las directivas y rechaza la plantilla y valores no locales', () => {
  assert.deepEqual(parseBrainDirectives(LOCAL_AGENTS), { use: 'local', slug: 'brain' })
  assert.deepEqual(parseBrainDirectives('- **BRAIN_USE:** local\n- **BRAIN_SLUG:** mi-brain'), {
    use: 'local',
    slug: 'mi-brain',
  })
  assert.equal(parseBrainDirectives('**BRAIN_USE:** local | otro\n**BRAIN_SLUG:** brain'), null)
  assert.equal(parseBrainDirectives('**BRAIN_USE:** otro\n**BRAIN_SLUG:** brain'), null)
  assert.equal(parseBrainDirectives('nada de brain'), null)
  assert.equal(parseBrainDirectives('**BRAIN_USE:** local').slug, undefined)
})

test('resolveBrainTarget: sube al AGENTS.md del proyecto y respeta valor no local/ausencia', async (t) => {
  const dir = await makeProject(t)
  const nested = join(dir, 'packages', 'x')
  await mkdir(nested, { recursive: true })
  assert.deepEqual(await resolveBrainTarget(nested), { slug: 'brain', agentsPath: join(dir, 'AGENTS.md') })

  const other = await makeProject(t, '**BRAIN_USE:** otro\n**BRAIN_SLUG:** brain\n')
  assert.equal(await resolveBrainTarget(other), null)

  const none = await makeProject(t, null)
  assert.equal(await resolveBrainTarget(none), null)
})

test('resolveBrainTarget: si falta BRAIN_SLUG usa el nombre del workspace', async (t) => {
  const dir = await makeProject(t, '**BRAIN_USE:** local\n')
  const target = await resolveBrainTarget(dir)
  assert.equal(target.slug, dir.split('/').pop().toLowerCase().replace(/[^a-z0-9]+/g, '-'))
})

test('agent/created: inyecta el contexto de brain con --brain y --budget', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness({ config: { budget: 1234 } })
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  assert.equal(harness.spawns.length, 1)
  const spec = harness.spawns[0]
  assert.equal(spec.cwd, dir)
  assert.deepEqual(spec.argv.slice(1), ['--brain', 'brain', 'context', '--budget', '1234'])
  assert.equal(agent.injected.length, 1)
  assert.equal(agent.injected[0].role, 'user')
  assert.equal(agent.injected[0].content[0].type, 'text')
  assert.match(agent.injected[0].content[0].text, /contexto de prueba/)
  assert.deepEqual(agent.injected[0].source, { kind: 'dsh-brain-local' })
})

test('agent/created: no inyecta con BRAIN_USE no local, sin AGENTS.md, en subagente o desactivado', async (t) => {
  const other = await makeProject(t, '**BRAIN_USE:** otro\n**BRAIN_SLUG:** brain\n')
  const none = await makeProject(t, null)
  const local = await makeProject(t)

  const h1 = makeHarness()
  await h1.emit('agent/created', { agent: makeAgent(other), source: 'startup' })
  assert.equal(h1.spawns.length, 0)

  const h2 = makeHarness()
  await h2.emit('agent/created', { agent: makeAgent(none), source: 'startup' })
  assert.equal(h2.spawns.length, 0)

  const h3 = makeHarness()
  await h3.emit('agent/created', { agent: makeAgent(local, { origin: 'subagent' }), source: 'startup' })
  assert.equal(h3.spawns.length, 0)

  const h4 = makeHarness({ config: { enabled: false } })
  await h4.emit('agent/created', { agent: makeAgent(local), source: 'startup' })
  assert.equal(h4.spawns.length, 0)
})

test('agent/created: si brain context falla no inyecta y avisa', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness({ exitCode: 2, stderr: 'no hay cerebros' })
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  assert.equal(agent.injected.length, 0)
  assert.equal(harness.warnings.length, 1)
  assert.match(harness.warnings[0], /brain context terminó con código 2/)
})

test('turn-stopping: con cambios fuera de Brain recuerda una sola vez y no bloquea', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness()
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  await harness.emit('tools/result', { name: 'edit', agent, arguments: { file_path: join(dir, 'src.js') } }, { isError: false })
  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  assert.equal(agent.steered.length, 1)
  assert.match(agent.steered[0].content[0].text, /no detecto escritura en Brain/)

  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  await harness.emit('agent/turn-stopping', { agent, turn: 2 })
  assert.equal(agent.steered.length, 1)
})

test('turn-stopping: una tool brain_* de escritura cancela el recordatorio', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness()
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  await harness.emit(
    'tools/result',
    { name: 'mcp__brain__brain_remember', agent, arguments: {} },
    { isError: false },
  )
  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  assert.equal(agent.steered.length, 0)
  assert.equal(isBrainWriteTool('mcp__brain__brain_remember'), true)
  assert.equal(isBrainWriteTool('mcp__brain__brain_search'), false)
})

test('turn-stopping: una edición de fichero dentro de ~/.brain/brains/<slug>/ cancela el recordatorio', async (t) => {
  const dir = await makeProject(t)
  const brainHome = join(dir, 'brainhome')
  const harness = makeHarness({ config: { brainHome } })
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  const brainFile = join(brainHome, 'brains', 'brain', 'wiki', 'pages', 'x.md')
  await harness.emit('tools/result', { name: 'edit', agent, arguments: { file_path: brainFile } }, { isError: false })
  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  assert.equal(agent.steered.length, 0)
})

test('turn-stopping: apply_patch que toca Brain cuenta como escritura', async (t) => {
  const dir = await makeProject(t)
  const brainHome = join(dir, 'brainhome')
  const harness = makeHarness({ config: { brainHome } })
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  const relativeBrainFile = 'brainhome/brains/brain/wiki/pages/x.md'
  const patch = `*** Begin Patch\n*** Update File: ${relativeBrainFile}\n@@\n-a\n+b\n*** End Patch\n`
  await harness.emit('tools/result', { name: 'apply_patch', agent, arguments: { input: patch } }, { isError: false })
  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  assert.equal(agent.steered.length, 0)
  assert.deepEqual(patchTouchedPaths(patch), [relativeBrainFile])
})

test('turn-stopping: una escritura fallida no cuenta; con cambios sí recuerda', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness()
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  await harness.emit(
    'tools/result',
    { name: 'mcp__brain__brain_update', agent, arguments: {} },
    { isError: true },
  )
  await harness.emit('tools/result', { name: 'write', agent, arguments: { file_path: join(dir, 'x.txt') } }, { isError: false })
  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  assert.equal(agent.steered.length, 1)
})

test('turn-stopping: sin cambios, tres turnos disparan el recordatorio una vez', async (t) => {
  const dir = await makeProject(t)
  const harness = makeHarness()
  const agent = makeAgent(dir)
  await harness.emit('agent/created', { agent, source: 'startup' })

  await harness.emit('agent/turn-stopping', { agent, turn: 1 })
  await harness.emit('agent/turn-stopping', { agent, turn: 2 })
  assert.equal(agent.steered.length, 0)
  await harness.emit('agent/turn-stopping', { agent, turn: 3 })
  assert.equal(agent.steered.length, 1)
  await harness.emit('agent/turn-stopping', { agent, turn: 4 })
  assert.equal(agent.steered.length, 1)
})

test('shellHasBrainWrite: detecta subcomandos de escritura de brain', () => {
  assert.equal(shellHasBrainWrite('brain remember "algo"'), true)
  assert.equal(shellHasBrainWrite('/Users/x/.local/bin/brain --brain brain edit abc'), true)
  assert.equal(shellHasBrainWrite('/Users/x/.local/bin/brain update'), false)
  assert.equal(shellHasBrainWrite('echo hola && brain session summary --close'), true)
  assert.equal(shellHasBrainWrite('brain search "x"'), false)
  assert.equal(shellHasBrainWrite('cat file | grep brain'), false)
  assert.equal(shellHasBrainWrite('brain session start "objetivo"'), false)
})
