/**
 * The steps of one turn, as the chat shows them.
 *
 * The app says what happens (`turn://step`): the question went out, the model
 * thinks, Synaplan searches the web, a file is written. This file keeps the
 * list for one answer. It is pure: every function takes the list and the time
 * and returns a new list, so a test needs no clock and no window.
 */

export const STEP_KINDS = [
  'ask',
  'think',
  'web_search',
  'web_fetch',
  'knowledge_search',
  'read_document',
  'list_files',
  'read_file',
  'write_file',
  'run_program',
  'check_site',
  'tool',
  'answer',
] as const

export type StepKind = (typeof STEP_KINDS)[number]
export type StepStatus = 'running' | 'ok' | 'error' | 'stopped'

/** How a turn ended. */
export type TurnEnd = 'done' | 'failed' | 'stopped'
/**
 * What an answer remembers of it: a turn that ran to its end remembers
 * nothing. `cut` is an answer the model could not finish, because it ran out
 * of room: the turn itself ended as any other.
 */
export type TurnOutcome = Exclude<TurnEnd, 'done'> | 'cut'
const OUTCOMES: readonly string[] = ['failed', 'stopped', 'cut'] satisfies readonly TurnOutcome[]

export interface TurnStep {
  kind: StepKind
  /** Search words, a host, a file name, a program name. Shown as written. */
  detail?: string
  status: StepStatus
  /** Milliseconds. For a step read from a stored chat: 0 and its duration. */
  startedAt: number
  endedAt?: number
}

/** One `turn://step` event from the app. */
export interface TurnStepEvent {
  kind: string
  phase: 'start' | 'end'
  detail?: string | null
  ok?: boolean | null
  /** A file the step wrote. */
  artifact?: string | null
}

/** A step as it is kept with the message on disk. */
export interface StoredStep {
  kind: string
  detail?: string | null
  status: string
  ms?: number
}

/** A kind a newer app or workspace may send is shown as "something else ran". */
export function knownKind(kind: string): StepKind {
  return (STEP_KINDS as readonly string[]).includes(kind) ? (kind as StepKind) : 'tool'
}

function lastRunning(steps: TurnStep[], kind: StepKind): number {
  for (let i = steps.length - 1; i >= 0; i--) {
    if (steps[i].status === 'running' && steps[i].kind === kind) {
      return i
    }
  }
  return -1
}

/** Take one event into the list. */
export function applyStepEvent(steps: TurnStep[], event: TurnStepEvent, now: number): TurnStep[] {
  const kind = knownKind(event.kind)
  const detail = event.detail?.trim() || undefined

  if (event.phase === 'start') {
    // The window may say "asking" itself before the app does: one is enough.
    if (kind === 'ask' && lastRunning(steps, 'ask') !== -1) {
      return steps
    }
    return [...steps, { kind, detail, status: 'running', startedAt: now }]
  }

  const status: StepStatus = event.ok === false ? 'error' : 'ok'
  const open = lastRunning(steps, kind)
  if (open === -1) {
    // An end without a start still happened: show it as done at once.
    return [...steps, { kind, detail, status, startedAt: now, endedAt: now }]
  }
  return steps.map((step, i) => (i === open ? { ...step, status, endedAt: now } : step))
}

const END_STATUS: Record<TurnEnd, StepStatus> = { done: 'ok', failed: 'error', stopped: 'stopped' }

/**
 * The turn is over: nothing stays running. A step that was still running when
 * the turn failed did not work, and one that was running when the person
 * pressed Stop was stopped; neither is shown as done.
 */
export function closeSteps(steps: TurnStep[], now: number, end: TurnEnd): TurnStep[] {
  return steps.map((step) =>
    step.status === 'running' ? { ...step, status: END_STATUS[end], endedAt: now } : step,
  )
}

/** The outcome a stored answer names, or none for anything else. */
export function knownOutcome(raw: string | undefined | null): TurnOutcome | undefined {
  return raw && OUTCOMES.includes(raw) ? (raw as TurnOutcome) : undefined
}

export function isLive(steps: TurnStep[]): boolean {
  return steps.some((step) => step.status === 'running')
}

/** How long a step took, or has taken so far. */
export function stepMs(step: TurnStep, now: number): number {
  return Math.max(0, (step.endedAt ?? now) - step.startedAt)
}

/**
 * The steps to list. A skill turn writes, calls something, and writes again:
 * of the finished "answer" steps only the last is kept, so the list tells
 * what was done and not how often the model spoke.
 */
export function listedSteps(steps: TurnStep[]): TurnStep[] {
  let lastAnswer = -1
  steps.forEach((step, i) => {
    if (step.kind === 'answer') {
      lastAnswer = i
    }
  })
  return steps.filter(
    (step, i) => step.kind !== 'answer' || step.status === 'running' || i === lastAnswer,
  )
}

export interface ReceiptPart {
  kind: StepKind
  /** Steps of this kind that worked. */
  done: number
  /** Steps of this kind that did not. */
  failed: number
}

/**
 * What the short line under an answer names: the work, not the asking and
 * answering, and not a step the person stopped before it was done. A step
 * that did not work is counted apart, so it is never worded as done.
 */
export function receiptParts(steps: TurnStep[]): ReceiptPart[] {
  const parts: ReceiptPart[] = []
  for (const step of steps) {
    if (step.kind === 'ask' || step.kind === 'answer' || step.status === 'stopped') {
      continue
    }
    let part = parts.find((candidate) => candidate.kind === step.kind)
    if (!part) {
      part = { kind: step.kind, done: 0, failed: 0 }
      parts.push(part)
    }
    if (step.status === 'error') {
      part.failed += 1
    } else {
      part.done += 1
    }
  }
  return parts
}

/** For the disk. A step still running is kept as it is; reading it back ends it. */
export function toStoredSteps(steps: TurnStep[], now: number): StoredStep[] {
  return steps.map((step) => ({
    kind: step.kind,
    ...(step.detail ? { detail: step.detail } : {}),
    status: step.status,
    ms: stepMs(step, now),
  }))
}

/** From the disk. A stored chat has no step that still runs. */
export function fromStoredSteps(stored: StoredStep[] | undefined | null): TurnStep[] {
  return (stored ?? []).map((step) => ({
    kind: knownKind(step.kind),
    ...(step.detail ? { detail: step.detail } : {}),
    status: step.status === 'error' || step.status === 'stopped' ? step.status : 'ok',
    startedAt: 0,
    endedAt: Math.max(0, step.ms ?? 0),
  }))
}

/**
 * The model's own name out of the key a project keeps (`provider:name:slot`).
 * The name may hold colons itself (`ollama:llama3:8b:chat`).
 */
export function shortModelName(key: string | undefined | null): string {
  const text = (key ?? '').trim()
  const first = text.indexOf(':')
  const last = text.lastIndexOf(':')
  return first !== -1 && last > first ? text.slice(first + 1, last) : text
}

/** Whole seconds for the eye: under a second is not worth a number. */
export function wholeSeconds(ms: number): number {
  return Math.round(ms / 1000)
}
