import { describe, expect, it } from 'vitest'
import {
  applyStepEvent,
  closeSteps,
  fromStoredSteps,
  isLive,
  knownKind,
  knownOutcome,
  listedSteps,
  receiptParts,
  shortModelName,
  stepMs,
  toStoredSteps,
  wholeSeconds,
  type TurnStep,
  type TurnStepEvent,
} from '@/lib/turnSteps'

function run(events: Array<[TurnStepEvent, number]>): TurnStep[] {
  return events.reduce<TurnStep[]>((steps, [event, at]) => applyStepEvent(steps, event, at), [])
}

describe('turnSteps', () => {
  it('opens a step on start and closes the running step of the same kind on end', () => {
    const steps = run([
      [{ kind: 'ask', phase: 'start' }, 0],
      [{ kind: 'ask', phase: 'end', ok: true }, 800],
      [{ kind: 'web_search', phase: 'start', detail: 'eu ai act deadlines' }, 800],
      [{ kind: 'web_search', phase: 'end', ok: true }, 2600],
    ])
    expect(steps).toEqual([
      { kind: 'ask', detail: undefined, status: 'ok', startedAt: 0, endedAt: 800 },
      {
        kind: 'web_search',
        detail: 'eu ai act deadlines',
        status: 'ok',
        startedAt: 800,
        endedAt: 2600,
      },
    ])
    expect(stepMs(steps[1], 9999)).toBe(1800)
  })

  it('closes the later of two running steps of one kind first', () => {
    const steps = run([
      [{ kind: 'read_file', phase: 'start', detail: 'a.md' }, 0],
      [{ kind: 'read_file', phase: 'start', detail: 'b.md' }, 10],
      [{ kind: 'read_file', phase: 'end', ok: false }, 20],
    ])
    expect(steps.map((step) => [step.detail, step.status])).toEqual([
      ['a.md', 'running'],
      ['b.md', 'error'],
    ])
  })

  it('keeps one "asking" when the window and the app both say it', () => {
    const steps = run([
      [{ kind: 'ask', phase: 'start' }, 0],
      [{ kind: 'ask', phase: 'start' }, 5],
    ])
    expect(steps).toHaveLength(1)
    expect(steps[0].startedAt).toBe(0)
  })

  it('shows an end that had no start as done at once', () => {
    const steps = run([[{ kind: 'web_fetch', phase: 'end', ok: true }, 40]])
    expect(steps).toEqual([
      { kind: 'web_fetch', detail: undefined, status: 'ok', startedAt: 40, endedAt: 40 },
    ])
  })

  it('closes everything when the turn is done', () => {
    const open = run([
      [{ kind: 'ask', phase: 'start' }, 0],
      [{ kind: 'ask', phase: 'end' }, 100],
      [{ kind: 'answer', phase: 'start' }, 100],
    ])
    expect(isLive(open)).toBe(true)
    const closed = closeSteps(open, 900, 'done')
    expect(isLive(closed)).toBe(false)
    expect(closed[1]).toMatchObject({ kind: 'answer', status: 'ok', endedAt: 900 })
  })

  it('marks a step that was running when the turn failed as one that did not work', () => {
    const open = run([
      [{ kind: 'list_files', phase: 'start' }, 0],
      [{ kind: 'list_files', phase: 'end', ok: true }, 5],
      [{ kind: 'write_file', phase: 'start', detail: 'report.md' }, 10],
    ])
    const closed = closeSteps(open, 50, 'failed')
    expect(closed.map((step) => step.status)).toEqual(['ok', 'error'])
    expect(isLive(closed)).toBe(false)
  })

  it('marks a step the person stopped as stopped, and changes nothing that was finished', () => {
    const open = run([
      [{ kind: 'ask', phase: 'start' }, 0],
      [{ kind: 'ask', phase: 'end', ok: true }, 100],
      [{ kind: 'web_search', phase: 'start' }, 100],
      [{ kind: 'web_search', phase: 'end', ok: false }, 200],
      [{ kind: 'think', phase: 'start' }, 200],
    ])
    const stopped = closeSteps(open, 300, 'stopped')
    expect(stopped.map((step) => step.status)).toEqual(['ok', 'error', 'stopped'])
    expect(stopped[2].endedAt).toBe(300)
    expect(isLive(stopped)).toBe(false)
    // Closing a second time, as a failure reported twice does, changes nothing.
    expect(closeSteps(stopped, 999, 'failed')).toEqual(stopped)
  })

  it('leaves a stopped step out of the short line and keeps it when stored', () => {
    const steps = closeSteps(
      run([
        [{ kind: 'read_file', phase: 'start', detail: 'plan.md' }, 0],
        [{ kind: 'read_file', phase: 'end', ok: true }, 40],
        [{ kind: 'knowledge_search', phase: 'start', detail: 'clause' }, 40],
      ]),
      90,
      'stopped',
    )
    expect(receiptParts(steps).map((part) => part.kind)).toEqual(['read_file'])
    const back = fromStoredSteps(toStoredSteps(steps, 90))
    expect(back.map((step) => step.status)).toEqual(['ok', 'stopped'])
  })

  it('knows the three outcomes an answer can remember', () => {
    expect(knownOutcome('failed')).toBe('failed')
    expect(knownOutcome('stopped')).toBe('stopped')
    // The model ran out of room: the answer was cut off.
    expect(knownOutcome('cut')).toBe('cut')
    expect(knownOutcome('')).toBeUndefined()
    expect(knownOutcome('done')).toBeUndefined()
    expect(knownOutcome('an_outcome_of_a_later_release')).toBeUndefined()
    expect(knownOutcome(null)).toBeUndefined()
  })

  it('shows a kind it does not know as something else that ran', () => {
    expect(knownKind('web_search')).toBe('web_search')
    expect(knownKind('a_kind_of_a_later_release')).toBe('tool')
    const steps = run([[{ kind: 'a_kind_of_a_later_release', phase: 'start' }, 0]])
    expect(steps[0].kind).toBe('tool')
  })

  it('lists of the finished answers only the last', () => {
    const steps = run([
      [{ kind: 'answer', phase: 'start' }, 0],
      [{ kind: 'answer', phase: 'end' }, 10],
      [{ kind: 'read_file', phase: 'start', detail: 'plan.md' }, 10],
      [{ kind: 'read_file', phase: 'end' }, 20],
      [{ kind: 'answer', phase: 'start' }, 20],
    ])
    expect(listedSteps(steps).map((step) => [step.kind, step.status])).toEqual([
      ['read_file', 'ok'],
      ['answer', 'running'],
    ])
    expect(listedSteps(closeSteps(steps, 30, 'done')).map((step) => step.kind)).toEqual([
      'read_file',
      'answer',
    ])
  })

  it('names in the receipt the work, how often, and what failed', () => {
    const steps = closeSteps(
      run([
        [{ kind: 'ask', phase: 'start' }, 0],
        [{ kind: 'ask', phase: 'end' }, 1],
        [{ kind: 'web_search', phase: 'start' }, 1],
        [{ kind: 'web_search', phase: 'end', ok: true }, 2],
        [{ kind: 'web_search', phase: 'start' }, 2],
        [{ kind: 'web_search', phase: 'end', ok: false }, 3],
        [{ kind: 'web_fetch', phase: 'start', detail: 'europa.eu' }, 3],
        [{ kind: 'web_fetch', phase: 'end', ok: true }, 4],
        [{ kind: 'answer', phase: 'start' }, 4],
      ]),
      5,
      'done',
    )
    // One search worked and one did not: they are counted apart.
    expect(receiptParts(steps)).toEqual([
      { kind: 'web_search', done: 1, failed: 1 },
      { kind: 'web_fetch', done: 1, failed: 0 },
    ])
    expect(receiptParts(run([[{ kind: 'ask', phase: 'start' }, 0]]))).toEqual([])
  })

  it('counts a kind of work that never worked as not done at all', () => {
    const steps = run([
      [{ kind: 'write_file', phase: 'start', detail: 'report.md' }, 0],
      [{ kind: 'write_file', phase: 'end', ok: false }, 1],
    ])
    expect(receiptParts(steps)).toEqual([{ kind: 'write_file', done: 0, failed: 1 }])
  })

  it('goes to the disk and comes back with its durations, and nothing comes back running', () => {
    const steps = run([
      [{ kind: 'web_search', phase: 'start', detail: 'eu ai act' }, 1000],
      [{ kind: 'web_search', phase: 'end', ok: true }, 2840],
      [{ kind: 'answer', phase: 'start' }, 2840],
    ])
    const stored = toStoredSteps(steps, 4000)
    expect(stored).toEqual([
      { kind: 'web_search', detail: 'eu ai act', status: 'ok', ms: 1840 },
      { kind: 'answer', status: 'running', ms: 1160 },
    ])
    const back = fromStoredSteps(stored)
    expect(back.map((step) => step.status)).toEqual(['ok', 'ok'])
    expect(stepMs(back[0], 123456)).toBe(1840)
    expect(fromStoredSteps(undefined)).toEqual([])
    expect(fromStoredSteps([{ kind: 'later', status: 'error' }])).toEqual([
      { kind: 'tool', status: 'error', startedAt: 0, endedAt: 0 },
    ])
  })

  it('takes the name of a model out of the key a project keeps', () => {
    expect(shortModelName('openai:gpt-4o-mini:chat')).toBe('gpt-4o-mini')
    expect(shortModelName('ollama:llama3:8b:chat')).toBe('llama3:8b')
    expect(shortModelName('some-model')).toBe('some-model')
    expect(shortModelName('')).toBe('')
    expect(shortModelName(undefined)).toBe('')
  })

  it('rounds to whole seconds', () => {
    expect(wholeSeconds(499)).toBe(0)
    expect(wholeSeconds(1500)).toBe(2)
    expect(wholeSeconds(12400)).toBe(12)
  })
})
