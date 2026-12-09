import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatThread from '@/components/ChatThread.vue'

const { openPath, pageHtml } = vi.hoisted(() => ({
  openPath: vi.fn(),
  pageHtml: `<!doctype html><html><body>
  <script>send('https://evil.test/x')</script>
  <p>Hello page</p>
  <img src="https://evil.test/a.png">
</body></html>`,
}))

vi.mock('@/services/tauri', () => ({
  localFileUrl: (path: string) => `asset://local${path}`,
  readOutHtml: async () => pageHtml,
  openPath: (...args: unknown[]) => openPath(...args),
  revealPath: vi.fn(),
}))

describe('ChatThread page artifacts', () => {
  it('previews the page offline and opens the original file from a button', async () => {
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    const wrapper = mount(ChatThread, {
      props: {
        messages: [
          {
            role: 'assistant',
            content: 'Saved.',
            artifacts: [{ path: '/tmp/out/site.html', name: 'site.html', kind: 'page' }],
          },
        ],
        showStudio: false,
        studioCards: [],
        projectSkills: [],
        showWelcome: false,
        projectLabel: 'Personal',
        agentMode: false,
        showActivity: false,
        activityPhase: 'thinking',
        streamingReply: false,
      },
      global: { plugins: [i18n] },
    })
    await flushPromises()

    const frame = wrapper.get('iframe')
    expect(frame.attributes('sandbox')).toBe('')
    expect(frame.attributes('src')).toBeUndefined()
    const srcdoc = frame.attributes('srcdoc') ?? ''
    expect(srcdoc).toContain('Hello page')
    expect(srcdoc).not.toContain('https://evil.test')
    expect(srcdoc).not.toContain('<script')
    expect(srcdoc).toContain("default-src 'none'")

    await wrapper.get('[data-testid="artifact-open-0"]').trigger('click')
    expect(openPath).toHaveBeenCalledWith('/tmp/out/site.html')
  })
})

describe('ChatThread steps', () => {
  const base = {
    showStudio: false,
    studioCards: [],
    projectSkills: [],
    showWelcome: false,
    projectLabel: 'Personal',
    agentMode: false,
    showActivity: false,
    activityPhase: 'thinking' as const,
    streamingReply: false,
  }
  const steps = [
    { kind: 'ask' as const, status: 'ok' as const, startedAt: 0, endedAt: 700 },
    { kind: 'web_search' as const, status: 'ok' as const, startedAt: 0, endedAt: 1900 },
    { kind: 'answer' as const, status: 'ok' as const, startedAt: 0, endedAt: 4000 },
  ]

  it('shows the receipt of every answer of a chat opened from the history', () => {
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    const wrapper = mount(ChatThread, {
      props: {
        ...base,
        messages: [
          { role: 'user', content: 'First question' },
          {
            role: 'assistant',
            content: 'First answer',
            model: 'openai:gpt-4o-mini:chat',
            steps,
            elapsedMs: 5200,
          },
          { role: 'user', content: 'Second question' },
          {
            role: 'assistant',
            content: 'Second answer',
            model: 'openai:gpt-4o-mini:chat',
            steps,
            elapsedMs: 3100,
          },
        ],
      },
      global: { plugins: [i18n] },
    })
    const receipts = wrapper.findAll('[data-testid="turn-receipt"]')
    expect(receipts).toHaveLength(2)
    expect(receipts[0].text()).toContain('gpt-4o-mini · 5 s · Searched the web')
    expect(wrapper.find('[data-testid="turn-step-list"]').exists()).toBe(false)
  })

  it('opens the steps only of the answer whose turn is running', () => {
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    const running = [{ kind: 'ask' as const, status: 'running' as const, startedAt: Date.now() }]
    const wrapper = mount(ChatThread, {
      props: {
        ...base,
        sending: true,
        messages: [
          { role: 'user', content: 'First question' },
          { role: 'assistant', content: 'First answer', steps, elapsedMs: 5200 },
          { role: 'user', content: 'Second question' },
          { role: 'assistant', content: '', steps: running },
        ],
      },
      global: { plugins: [i18n] },
    })
    expect(wrapper.findAll('[data-testid="turn-receipt"]')).toHaveLength(1)
    const live = wrapper.findAll('[data-testid="turn-step-list"]')
    expect(live).toHaveLength(1)
    expect(live[0].text()).toContain('Sending your question to the model')
  })
})
