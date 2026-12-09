import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import TurnSteps from '@/components/TurnSteps.vue'
import { STEP_KINDS, type TurnOutcome, type TurnStep } from '@/lib/turnSteps'

interface Props {
  steps: TurnStep[]
  live?: boolean
  model?: string
  elapsedMs?: number
  thinking?: string
  outcome?: TurnOutcome
}

function factory(props: Props, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(TurnSteps, { props, global: { plugins: [i18n] } })
}

const finished: TurnStep[] = [
  { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 900 },
  { kind: 'web_search', detail: 'eu ai act deadlines', status: 'ok', startedAt: 0, endedAt: 1800 },
  { kind: 'web_search', detail: 'eu ai act fines', status: 'ok', startedAt: 0, endedAt: 2100 },
  { kind: 'web_fetch', detail: 'europa.eu', status: 'ok', startedAt: 0, endedAt: 1200 },
  { kind: 'answer', status: 'ok', startedAt: 0, endedAt: 6000 },
]

describe('TurnSteps', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-09T10:00:00Z'))
  })
  afterEach(() => vi.useRealTimers())

  it('lists a running turn in the interface language, with what a step is about', () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: Date.now() - 900, endedAt: Date.now() },
      {
        kind: 'web_search',
        detail: 'eu ai act deadlines',
        status: 'running',
        startedAt: Date.now(),
      },
    ]
    const english = factory({ steps, live: true })
    const list = english.get('[data-testid="turn-step-list"]')
    expect(list.attributes('role')).toBe('status')
    expect(list.text()).toContain('Question sent')
    expect(list.text()).toContain('Searching the web')
    expect(list.text()).toContain('eu ai act deadlines')
    expect(english.find('[data-testid="turn-receipt"]').exists()).toBe(false)

    const german = factory({ steps, live: true }, 'de')
    expect(german.text()).toContain('Frage gesendet')
    expect(german.text()).toContain('Suche im Web')
    expect(german.text()).not.toContain('Searching')
  })

  it('shows the seconds of a running step only after a moment', async () => {
    const steps: TurnStep[] = [{ kind: 'think', status: 'running', startedAt: Date.now() }]
    const wrapper = factory({ steps, live: true })
    expect(wrapper.find('.step-seconds').exists()).toBe(false)

    await vi.advanceTimersByTimeAsync(2000)
    expect(wrapper.find('.step-seconds').exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(2000)
    expect(wrapper.get('.step-seconds').text()).toBe('4 s')
  })

  it('says that it is still working between two steps', () => {
    const steps: TurnStep[] = [{ kind: 'read_file', status: 'ok', startedAt: 0, endedAt: 40 }]
    const wrapper = factory({ steps, live: true })
    expect(wrapper.get('[data-testid="turn-steps-working"]').text()).toContain('Working on it')
  })

  it('shows the latest words of the thinking under the running step', () => {
    const steps: TurnStep[] = [{ kind: 'think', status: 'running', startedAt: Date.now() }]
    const long = `${'a'.repeat(400)} the end of the thought`
    const wrapper = factory({ steps, live: true, thinking: long })
    const shown = wrapper.get('[data-testid="turn-thinking"]').text()
    expect(shown.startsWith('…')).toBe(true)
    expect(shown.endsWith('the end of the thought')).toBe(true)
    expect(shown.length).toBeLessThan(long.length)
  })

  it('folds a finished turn into one line and opens the steps on a click', async () => {
    const wrapper = factory({
      steps: finished,
      model: 'openai:gpt-4o-mini:chat',
      elapsedMs: 12400,
    })
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('gpt-4o-mini · 12 s · Searched the web ×2 · Read a web page')
    expect(receipt.attributes('aria-expanded')).toBe('false')
    expect(wrapper.find('[data-testid="turn-step-list"]').exists()).toBe(false)

    await receipt.trigger('click')
    expect(receipt.attributes('aria-expanded')).toBe('true')
    const rows = wrapper.get('[data-testid="turn-step-list"]').findAll('li')
    expect(rows.map((row) => row.attributes('data-kind'))).toEqual([
      'ask',
      'web_search',
      'web_search',
      'web_fetch',
      'answer',
    ])
    expect(rows[1].text()).toContain('eu ai act deadlines')
    expect(rows[1].text()).toContain('2 s')
    expect(wrapper.find('.spinner').exists()).toBe(false)

    await receipt.trigger('click')
    expect(wrapper.find('[data-testid="turn-step-list"]').exists()).toBe(false)
  })

  it('marks a turn in which a step did not work', async () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 500 },
      { kind: 'write_file', detail: 'report.md', status: 'error', startedAt: 0, endedAt: 30 },
    ]
    const wrapper = factory({ steps })
    expect(wrapper.get('.receipt-mark').classes()).toContain('failed')
    // The line does not say a file was written when the write did not work.
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).not.toContain('Wrote a file')
    expect(receipt.text()).toContain('Did not work: 1')
    await receipt.trigger('click')
    // A step that did not work names the attempt, not a result.
    expect(wrapper.get('li.error').text()).toContain('Writing a file')
    expect(wrapper.get('li.error').text()).not.toContain('Wrote a file')
    expect(wrapper.get('li.error').text()).toContain('did not work')
  })

  it('counts in the line only the work that was done, and what did not work apart', () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 500 },
      { kind: 'web_search', detail: 'eu ai act', status: 'ok', startedAt: 0, endedAt: 900 },
      {
        kind: 'web_search',
        detail: 'eu ai act fines',
        status: 'error',
        startedAt: 0,
        endedAt: 700,
      },
      { kind: 'web_fetch', detail: 'europa.eu', status: 'error', startedAt: 0, endedAt: 300 },
      { kind: 'answer', status: 'ok', startedAt: 0, endedAt: 4000 },
    ]
    const wrapper = factory({ steps, model: 'openai:gpt-4o-mini:chat', elapsedMs: 6200 })
    const text = wrapper.get('[data-testid="turn-receipt"]').text()
    // One search worked: no "×2". The page was never read: it is not named as read.
    expect(text).toContain('gpt-4o-mini · 6 s · Searched the web · Did not work: 2')
    expect(text).not.toContain('×2')
    expect(text).not.toContain('Read a web page')

    const german = factory({ steps }, 'de')
    expect(german.get('[data-testid="turn-receipt"]').text()).toContain(
      'Im Web gesucht · Nicht geklappt: 2',
    )
  })

  it('says that a turn did not finish, even when every step it got to worked', () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 500 },
      { kind: 'web_search', detail: 'eu ai act', status: 'ok', startedAt: 0, endedAt: 900 },
    ]
    const wrapper = factory({ steps, model: 'openai:gpt-4o-mini:chat', outcome: 'failed' })
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('gpt-4o-mini · Searched the web · Did not finish')
    expect(wrapper.get('.receipt-mark').classes()).toContain('failed')
    expect(wrapper.get('.receipt-mark').text()).toBe('✕')

    const german = factory({ steps, outcome: 'failed' }, 'de')
    expect(german.get('[data-testid="turn-receipt"]').text()).toContain('Nicht fertig geworden')
  })

  it('says that an answer was cut off, and marks it as not whole and not failed', () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 500 },
      { kind: 'web_search', detail: 'oak', status: 'ok', startedAt: 0, endedAt: 900 },
    ]
    const wrapper = factory({ steps, model: 'openai:gpt-4o-mini:chat', outcome: 'cut' })
    expect(wrapper.get('[data-testid="turn-receipt"]').text()).toContain(
      'gpt-4o-mini · Searched the web · Cut off',
    )
    expect(wrapper.get('.receipt-mark').classes()).toContain('stopped')
    expect(wrapper.get('.receipt-mark').classes()).not.toContain('failed')

    const german = factory({ steps, outcome: 'cut' }, 'de')
    expect(german.get('[data-testid="turn-receipt"]').text()).toContain('Abgeschnitten')
  })

  it('never words a step the person stopped as done', async () => {
    const steps: TurnStep[] = [
      { kind: 'ask', status: 'ok', startedAt: 0, endedAt: 500 },
      { kind: 'read_file', detail: 'plan.md', status: 'ok', startedAt: 0, endedAt: 40 },
      {
        kind: 'knowledge_search',
        detail: 'termination clause',
        status: 'stopped',
        startedAt: 0,
        endedAt: 1200,
      },
    ]
    const wrapper = factory({ steps, outcome: 'stopped' })
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('Read a file · Stopped')
    expect(receipt.text()).not.toContain('Searched your project files')
    expect(wrapper.get('.receipt-mark').classes()).toContain('stopped')
    expect(wrapper.get('.receipt-mark').classes()).not.toContain('failed')

    await receipt.trigger('click')
    const row = wrapper.get('li.stopped')
    expect(row.text()).toContain('Searching your project files')
    expect(row.text()).toContain('termination clause')
    expect(row.text()).toContain('stopped')
    expect(row.text()).not.toContain('did not work')
    expect(wrapper.find('.spinner').exists()).toBe(false)
  })

  it('draws nothing for an answer without steps', () => {
    expect(factory({ steps: [] }).find('[data-testid="turn-steps"]').exists()).toBe(false)
  })

  it('has words for every kind of step, running and done', () => {
    const steps = messages.en.chat.steps
    for (const kind of STEP_KINDS) {
      expect(steps.live[kind], `live.${kind}`).toBeTruthy()
      expect(steps.done[kind], `done.${kind}`).toBeTruthy()
    }
  })
})
