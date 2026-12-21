/**
 * dsh-brain-local — plugin nativo (bundle Cordis host-only) de Brain para
 * DeepSeek Harness.
 *
 * Inyecta el contexto acotado de Brain al crear un agente en un proyecto con
 * `BRAIN_USE: local` y recuerda una vez al cerrar el turno si hubo trabajo sin
 * escritura en Brain. No usa transcript ni los hooks de Claude.
 */

import {
  MIN_TURNS,
  REMINDER_TEXT,
  brainDirectory,
  createBrainMessage,
  isChangeTool,
  normalizeConfig,
  observesBrainWrite,
  resolveBrainTarget,
  toolShortName,
} from './lib.js'

export const name = 'dsh-brain-local'
export const inject = ['subprocess']

const STDOUT_MAX_BYTES = 512 * 1024
const STDERR_MAX_BYTES = 64 * 1024
const TERMINATE_GRACE_MS = 1000

function errorText(error) {
  return error instanceof Error ? error.message : String(error)
}

function warn(ctx, message) {
  try {
    ctx.logger?.warn?.(`[dsh-brain-local] ${message}`)
  } catch {
    // El logger es opcional; un fallo suyo no puede romper la sesión.
  }
}

/**
 * Ejecuta `brain --brain <slug> context --budget <n>` con el servicio de
 * subprocesos de DSH y devuelve el texto. Lanza si falla o agota el timeout.
 */
async function loadBrainContext(ctx, config, slug, cwd, signal) {
  const subprocess = ctx.subprocess
  if (!subprocess) throw new Error('el servicio subprocess no está disponible')

  const timeout = AbortSignal.timeout(config.timeoutMs)
  const combined = signal ? AbortSignal.any([signal, timeout]) : timeout

  let executable
  try {
    executable = await subprocess.resolveExecutable(config.binary, undefined, combined)
  } catch (error) {
    throw new Error(`no se encontró el binario "${config.binary}": ${errorText(error)}`)
  }

  const argv = [executable, '--brain', slug, 'context', '--budget', String(config.budget)]
  if (config.brainHome) argv.push('--home', config.brainHome)

  const handle = subprocess.spawn({
    argv,
    cwd,
    stdio: {
      stdin: 'ignore',
      stdout: { maxBytes: STDOUT_MAX_BYTES },
      stderr: { maxBytes: STDERR_MAX_BYTES },
    },
    graceMs: TERMINATE_GRACE_MS,
    signal: combined,
  })

  let outcome
  try {
    outcome = await handle.done
  } catch (error) {
    throw new Error(`no se pudo ejecutar brain context: ${errorText(error)}`)
  }

  const stdout = handle.collected.stdout?.readFrom(0)?.text ?? ''
  const stderr = handle.collected.stderr?.readFrom(0)?.text ?? ''

  if (combined.aborted) {
    throw new Error(signal?.aborted ? 'brain context cancelado' : `brain context agotó ${config.timeoutMs} ms`)
  }
  if (outcome.exitCode !== 0) {
    const detail = stderr.trim().slice(0, 300)
    throw new Error(`brain context terminó con código ${outcome.exitCode}${detail ? `: ${detail}` : ''}`)
  }
  const text = stdout.trim()
  if (!text) throw new Error('brain context no devolvió texto')
  return text
}

export function apply(ctx, rawConfig = {}) {
  const config = normalizeConfig(rawConfig)
  if (!config.enabled) return

  /** @type {WeakMap<object, object>} */
  const agents = new WeakMap()

  ctx.on('agent/created', async (payload) => {
    const agent = payload?.agent
    const header = agent?.session?.header
    if (!agent || !header?.cwd) return

    // Un subagente hereda contexto del padre; no inyectar el brain dos veces.
    if (header.origin === 'subagent' || header.delegationDepth) return

    let target
    try {
      target = await resolveBrainTarget(header.cwd, { slug: config.slug })
    } catch (error) {
      warn(ctx, `no se pudo leer el AGENTS.md del proyecto: ${errorText(error)}`)
      return
    }
    if (!target) return

    const state = {
      cwd: header.cwd,
      slug: target.slug,
      brainDir: brainDirectory(config, target.slug),
      turns: 0,
      lastTurn: -1,
      changed: false,
      wroteBrain: false,
      reminded: false,
    }
    agents.set(agent, state)

    try {
      const text = await loadBrainContext(ctx, config, target.slug, header.cwd, payload.signal)
      agent.inject(createBrainMessage(text))
    } catch (error) {
      warn(ctx, `sin contexto de Brain: ${errorText(error)}`)
    }
  })

  // Efecto colateral de solo observación: nunca altera el resultado de la tool.
  ctx.on('tools/result', (exec, result) => {
    if (!exec?.agent || result?.isError) return
    const state = agents.get(exec.agent)
    if (!state) return
    try {
      if (isChangeTool(exec.name)) state.changed = true
      if (observesBrainWrite(exec, state)) state.wroteBrain = true
    } catch {
      // Un observador jamás debe tumbar la ejecución de la tool.
    }
  })

  ctx.on('agent/turn-stopping', (payload) => {
    const agent = payload?.agent
    const state = agent ? agents.get(agent) : undefined
    if (!agent || !state) return
    if (state.lastTurn === payload.turn) return
    state.lastTurn = payload.turn
    state.turns += 1

    if (!config.reminder || state.reminded || state.wroteBrain) return
    if (!state.changed && state.turns < MIN_TURNS) return

    state.reminded = true
    try {
      agent.steer(createBrainMessage(REMINDER_TEXT))
    } catch (error) {
      warn(ctx, `no se pudo recordar el cierre de Brain: ${errorText(error)}`)
    }
  })
}

export { toolShortName }
