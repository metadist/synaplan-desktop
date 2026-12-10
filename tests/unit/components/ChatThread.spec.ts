import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatThread from '@/components/ChatThread.vue'
import type { UiMessage } from '@/composables/useChatActivity'

const { openPath, openUrl, pageHtml } = vi.hoisted(() => ({
  openPath: vi.fn(),
  openUrl: vi.fn(),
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
  openUrl: (...args: unknown[]) => openUrl(...args),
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

describe('ChatThread comforts', () => {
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
  const exchange: UiMessage[] = [
    { role: 'user', content: 'What is oak?' },
    {
      role: 'assistant',
      content: 'A hard wood [1](https://www.wood.example/oak), see https://trees.example.org/oak.',
    },
  ]

  function thread(props: {
    messages: UiMessage[]
    sending?: boolean
    webOn?: boolean
    editing?: boolean
  }) {
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    return mount(ChatThread, {
      props: { ...base, ...props },
      global: { plugins: [i18n] },
      attachTo: document.body,
    })
  }

  it('lists the sources of a finished answer and opens one in the browser', async () => {
    const wrapper = thread({ messages: exchange })
    const chips = wrapper.get('[data-testid="message-sources"]').findAll('button')
    expect(chips.map((chip) => chip.text())).toEqual(['1wood.example', '2trees.example.org'])

    await chips[1].trigger('click')
    expect(openUrl).toHaveBeenCalledWith('https://trees.example.org/oak')
  })

  it('holds the sources back while the answer is still written', () => {
    const wrapper = thread({ messages: exchange, sending: true })
    expect(wrapper.find('[data-testid="message-sources"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(false)
  })

  it('offers the next steps under the last answer only, and hands on what was picked', async () => {
    const wrapper = thread({
      messages: [
        ...exchange,
        { role: 'user', content: 'And beech?' },
        { role: 'assistant', content: 'Softer.' },
      ],
      webOn: true,
    })
    expect(wrapper.findAll('[data-testid="chat-next"]')).toHaveLength(1)

    await wrapper.get('[data-testid="chat-next-again"]').trigger('click')
    await wrapper.get('[data-testid="chat-next-sources"]').trigger('click')
    expect(wrapper.emitted('next')).toEqual([
      [null],
      ['Check that against sources on the web and name them.'],
    ])
  })

  it('offers no next step without an answer to a question', () => {
    // A greeting of the app, an answer without words, a question that is still open.
    const lists: UiMessage[][] = [
      [{ role: 'assistant', content: 'Hello.' }],
      [exchange[0], { role: 'assistant', content: '  ' }],
      [exchange[0]],
      [],
    ]
    for (const list of lists) {
      expect(thread({ messages: list }).find('[data-testid="chat-next"]').exists()).toBe(false)
    }
  })

  it('lets the last message of the person be changed, and no other', async () => {
    const wrapper = thread({
      messages: [
        ...exchange,
        { role: 'user', content: 'And beech?' },
        { role: 'assistant', content: 'Softer.' },
      ],
    })
    const users = wrapper.findAll('.msg.user')
    expect(users[0].find('[data-testid="chat-edit-last"]').exists()).toBe(false)
    const edit = users[1].get('[data-testid="chat-edit-last"]')
    expect(edit.text()).toBe('✎ Edit')
    expect(edit.attributes('title')).toBe('Change this message and send it again')

    await edit.trigger('click')
    expect(wrapper.emitted('edit')).toHaveLength(1)
  })

  it('offers no change without an answer, or while a turn runs', () => {
    const lists: Array<{ messages: UiMessage[]; sending?: boolean }> = [
      { messages: [{ role: 'assistant', content: 'Hello.' }] },
      { messages: [exchange[0]] },
      { messages: [] },
      { messages: exchange, sending: true },
    ]
    for (const props of lists) {
      expect(thread(props).find('[data-testid="chat-edit-last"]').exists()).toBe(false)
    }
    // A turn that failed or was stopped left an answer: its message can be changed.
    const stopped = thread({
      messages: [exchange[0], { role: 'assistant', content: '', outcome: 'stopped' }],
    })
    expect(stopped.find('[data-testid="chat-edit-last"]').exists()).toBe(true)
  })

  it('marks what leaves while the message is being changed, and holds the next steps back', () => {
    const wrapper = thread({
      messages: [
        ...exchange,
        { role: 'user', content: 'And beech?' },
        { role: 'assistant', content: 'Softer.' },
      ],
      editing: true,
    })
    const marked = wrapper.findAll('.msg').map((msg) => msg.classes('changing'))
    expect(marked).toEqual([false, false, true, true])
    expect(wrapper.get('[data-testid="chat-edit-note"]').text()).toBe('Being changed')
    expect(wrapper.find('[data-testid="chat-edit-last"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(false)
  })

  it('offers only to ask again after a turn that was stopped', () => {
    const wrapper = thread({
      messages: [exchange[0], { role: 'assistant', content: 'A hard', outcome: 'stopped' }],
    })
    const row = wrapper.get('[data-testid="chat-next"]')
    expect(row.findAll('button').map((button) => button.text())).toEqual(['↻ Ask again'])
  })

  it('stays where the person reads, and offers the way back to the latest', async () => {
    const wrapper = thread({ messages: exchange })
    const list = wrapper.element as HTMLElement
    // jsdom lays nothing out: the sizes are given, the top stays inside them.
    let height = 900
    let top = 0
    Object.defineProperty(list, 'clientHeight', { get: () => 100 })
    Object.defineProperty(list, 'scrollHeight', { get: () => height })
    Object.defineProperty(list, 'scrollTop', {
      get: () => top,
      set: (value: number) => {
        top = Math.max(0, Math.min(value, height - 100))
      },
    })
    const view = wrapper.vm as unknown as { scrollToBottom: (force?: boolean) => Promise<void> }

    // The chat opens at its end.
    await view.scrollToBottom(true)
    expect(list.scrollTop).toBe(800)
    expect(wrapper.find('[data-testid="chat-jump-latest"]').exists()).toBe(false)

    // The person scrolls up; more text arrives.
    list.scrollTop = 200
    await wrapper.trigger('scroll')
    height = 1400
    await view.scrollToBottom()
    expect(list.scrollTop).toBe(200)

    await wrapper.get('[data-testid="chat-jump-latest"]').trigger('click')
    await flushPromises()
    expect(list.scrollTop).toBe(1300)
    expect(wrapper.find('[data-testid="chat-jump-latest"]').exists()).toBe(false)
  })

  it('follows what the end of a turn adds, unless the person reads further up', async () => {
    const wrapper = thread({ messages: exchange, sending: true })
    const list = wrapper.element as HTMLElement
    let height = 900
    let top = 0
    Object.defineProperty(list, 'clientHeight', { get: () => 100 })
    Object.defineProperty(list, 'scrollHeight', { get: () => height })
    Object.defineProperty(list, 'scrollTop', {
      get: () => top,
      set: (value: number) => {
        top = Math.max(0, Math.min(value, height - 100))
      },
    })
    const view = wrapper.vm as unknown as { scrollToBottom: (force?: boolean) => Promise<void> }
    await view.scrollToBottom(true)
    expect(list.scrollTop).toBe(800)

    // The turn ends: the sources and the next steps come in under the answer.
    height = 1100
    await wrapper.setProps({ sending: false })
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(true)
    expect(list.scrollTop).toBe(1000)

    // The same with the person further up: the view stays.
    await wrapper.setProps({ sending: true })
    list.scrollTop = 300
    await wrapper.trigger('scroll')
    height = 1400
    await wrapper.setProps({ sending: false })
    await flushPromises()
    expect(list.scrollTop).toBe(300)
  })
})
