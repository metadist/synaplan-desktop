import { beforeEach, describe, expect, it, vi } from 'vitest'

const invokeMock = vi.fn()
const listenMock = vi.fn()

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => invokeMock(cmd, args),
}))
vi.mock('@tauri-apps/api/event', () => ({
  listen: (event: string, cb: unknown) => listenMock(event, cb),
}))

import * as api from '@/services/tauri'
import { localDay } from '@/lib/localDay'

describe('tauri service wrappers', () => {
  beforeEach(() => {
    invokeMock.mockReset()
    listenMock.mockReset()
  })

  it('pair forwards camelCase argument keys the Rust side expects', async () => {
    invokeMock.mockResolvedValue({ paired: true })
    await api.pair('https://web.synaplan.com', 'ABCD1234', "Jan's laptop")
    expect(invokeMock).toHaveBeenCalledWith('pair', {
      baseUrl: 'https://web.synaplan.com',
      code: 'ABCD1234',
      deviceName: "Jan's laptop",
    })
  })

  it('startBrowserConnect hands over the address, the computer, the state and the page words', async () => {
    invokeMock.mockResolvedValue({ url: 'https://web.synaplan.com/connect/desktop', opened: true })
    const pages = { title: 'Synaplan Desktop', connected: 'Connected.', failed: 'Failed.' }
    await api.startBrowserConnect('https://web.synaplan.com', "Jan's laptop", 'a'.repeat(64), pages)
    expect(invokeMock).toHaveBeenCalledWith('start_browser_connect', {
      baseUrl: 'https://web.synaplan.com',
      deviceName: "Jan's laptop",
      nonce: 'a'.repeat(64),
      pages,
    })

    invokeMock.mockResolvedValue({ paired: false })
    await api.cancelBrowserConnect()
    expect(invokeMock).toHaveBeenLastCalledWith('cancel_browser_connect', { nonce: null })
    expect(await api.cancelBrowserConnect('a'.repeat(64))).toEqual({ paired: false })
    expect(invokeMock).toHaveBeenLastCalledWith('cancel_browser_connect', {
      nonce: 'a'.repeat(64),
    })
  })

  it('the connect result arrives as an event', async () => {
    listenMock.mockResolvedValue(() => {})
    const done = vi.fn()
    const failed = vi.fn()
    await api.onConnectDone(done)
    await api.onConnectFailed(failed)

    const handlers = new Map(listenMock.mock.calls.map(([event, cb]) => [event, cb]))
    const refusal = { nonce: 'n1', error: { code: 'plan_required', message: 'x' } }
    handlers.get('connect://done')({ payload: { nonce: 'n1', status: { paired: true } } })
    handlers.get('connect://failed')({ payload: refusal })

    expect(done).toHaveBeenCalledWith({ nonce: 'n1', status: { paired: true } })
    expect(failed).toHaveBeenCalledWith(refusal)
  })

  it('validateBaseUrl passes the url argument', async () => {
    invokeMock.mockResolvedValue('https://web.synaplan.com')
    await api.validateBaseUrl('web.synaplan.com')
    expect(invokeMock).toHaveBeenCalledWith('validate_base_url', { url: 'web.synaplan.com' })
  })

  it('sendChat scopes the turn to a project and never sends a model itself', async () => {
    invokeMock.mockResolvedValue(undefined)
    await api.sendChat('p1', [{ role: 'user', content: 'hi' }])
    expect(invokeMock).toHaveBeenCalledWith('send_chat', {
      projectId: 'p1',
      messages: [{ role: 'user', content: 'hi' }],
      assistantId: null,
    })
    await api.sendAgentChat('p1', [{ role: 'user', content: 'hi' }], true, 9)
    expect(invokeMock).toHaveBeenCalledWith('send_agent_chat', {
      projectId: 'p1',
      messages: [{ role: 'user', content: 'hi' }],
      allowExec: true,
      assistantId: 9,
      localDay: {
        today: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
        timezone: expect.any(String),
      },
    })
  })

  it('localDay reports the local calendar day, not the UTC one', () => {
    expect(localDay(new Date(2026, 0, 2, 0, 30)).today).toBe('2026-01-02')
    expect(localDay().timezone.length).toBeGreaterThan(0)
  })

  it('listAssistants is a plain read; binding is a project patch', async () => {
    invokeMock.mockResolvedValue([])
    await api.listAssistants()
    expect(invokeMock).toHaveBeenCalledWith('list_assistants', undefined)
  })

  it('onChatToken subscribes to the chat token event', async () => {
    listenMock.mockResolvedValue(() => {})
    await api.onChatToken(() => {})
    expect(listenMock).toHaveBeenCalledWith('chat://token', expect.any(Function))
  })

  it('onChatTruncated subscribes to the chat truncated event', async () => {
    listenMock.mockResolvedValue(() => {})
    await api.onChatTruncated(() => {})
    expect(listenMock).toHaveBeenCalledWith('chat://truncated', expect.any(Function))
  })

  it('project wrappers forward camelCase keys and never build paths', async () => {
    invokeMock.mockResolvedValue({ projects: [], activeId: '', personalId: '' })
    await api.createProject('Kitchen', 'de', 'abc')
    expect(invokeMock).toHaveBeenCalledWith('create_project', {
      name: 'Kitchen',
      dictationLanguage: 'de',
      copyModelsFrom: 'abc',
      purpose: null,
    })
    await api.createProject('Thesis', 'de', null, 'study')
    expect(invokeMock).toHaveBeenCalledWith('create_project', {
      name: 'Thesis',
      dictationLanguage: 'de',
      copyModelsFrom: null,
      purpose: 'study',
    })
    await api.updateProject('abc', { defaultAssistantId: null })
    expect(invokeMock).toHaveBeenCalledWith('update_project', {
      id: 'abc',
      patch: { defaultAssistantId: null },
    })
    await api.deleteProject('abc', true)
    expect(invokeMock).toHaveBeenCalledWith('delete_project', { id: 'abc', removeFiles: true })
    await api.setActiveProject('abc')
    expect(invokeMock).toHaveBeenCalledWith('set_active_project', { id: 'abc' })
  })

  it('window preferences and storage info are plain reads and writes', async () => {
    const prefs = { language: 'de', sidebarCollapsed: true, historyCollapsed: false }
    invokeMock.mockResolvedValue(prefs)
    await api.setUiPrefs(prefs)
    expect(invokeMock).toHaveBeenCalledWith('set_ui_prefs', { prefs })
    await api.getUiPrefs()
    expect(invokeMock).toHaveBeenCalledWith('get_ui_prefs', undefined)
    await api.getStorageInfo()
    expect(invokeMock).toHaveBeenCalledWith('get_storage_info', undefined)
  })

  it('applyDefaultModels only names the project — the Rust side picks from the catalog', async () => {
    invokeMock.mockResolvedValue({ id: 'abc' })
    await api.applyDefaultModels('abc')
    expect(invokeMock).toHaveBeenCalledWith('apply_default_models', { projectId: 'abc' })
  })

  it('chat thread wrappers scope every call to a project', async () => {
    invokeMock.mockResolvedValue([])
    await api.listChats('p1')
    expect(invokeMock).toHaveBeenCalledWith('list_chats', { projectId: 'p1' })
    await api.loadChat('p1', 'c1')
    expect(invokeMock).toHaveBeenCalledWith('load_chat', { projectId: 'p1', chatId: 'c1' })
    await api.deleteChat('p1', 'c1')
    expect(invokeMock).toHaveBeenCalledWith('delete_chat', { projectId: 'p1', chatId: 'c1' })
  })

  it('exposes exactly the eight model slots', () => {
    expect(api.MODEL_SLOTS).toEqual([
      'chat',
      'voice',
      'speak',
      'vision',
      'image',
      'video',
      'embed',
      'docs',
    ])
  })

  it('classifyGeneration falls back locally when the Rust command is missing', async () => {
    invokeMock.mockRejectedValue(new Error('classify_generation not found'))
    await expect(api.classifyGeneration('ein echtes bild einer katze')).resolves.toBe('image')
    await expect(api.classifyGeneration('und wer ist jetzt mats?')).resolves.toBeNull()
  })

  it('asCommandError narrows structured and unstructured errors', () => {
    expect(api.asCommandError({ code: 'network', message: 'x' })).toEqual({
      code: 'network',
      message: 'x',
    })
    expect(api.asCommandError('boom')).toEqual({ code: 'unexpected', message: 'boom' })
  })
})
