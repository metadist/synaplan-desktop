import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { KeepAlive, defineComponent, h as h2, ref } from 'vue'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'

// Capture the event callbacks the view registers so a test can drive them.
const h = vi.hoisted(() => ({
  tokenCb: null as ((t: string) => void) | null,
  truncatedCb: null as (() => void) | null,
  doneCb: null as (() => void) | null,
  errorCb: null as ((e: { code: string; message: string }) => void) | null,
  agentTextCb: null as ((t: string) => void) | null,
  agentDoneCb: null as (() => void) | null,
  stepCb: null as ((e: TurnStepEvent) => void) | null,
  thinkingCb: null as ((t: string) => void) | null,
  siteCb: null as ((view: SiteView) => void) | null,
  dropCb: null as ((e: FileDropEvent) => void) | null,
}))

vi.mock('@/services/tauri', () => ({
  onChatToken: vi.fn(async (cb: (t: string) => void) => {
    h.tokenCb = cb
    return () => {}
  }),
  onChatTruncated: vi.fn(async (cb: () => void) => {
    h.truncatedCb = cb
    return () => {}
  }),
  onChatDone: vi.fn(async (cb: () => void) => {
    h.doneCb = cb
    return () => {}
  }),
  onChatError: vi.fn(async (cb: (e: { code: string; message: string }) => void) => {
    h.errorCb = cb
    return () => {}
  }),
  onAgentText: vi.fn(async (cb: (t: string) => void) => {
    h.agentTextCb = cb
    return () => {}
  }),
  onTurnStep: vi.fn(async (cb: (e: TurnStepEvent) => void) => {
    h.stepCb = cb
    return () => {}
  }),
  onTurnThinking: vi.fn(async (cb: (t: string) => void) => {
    h.thinkingCb = cb
    return () => {}
  }),
  onTurnSite: vi.fn(async (cb: (view: SiteView) => void) => {
    h.siteCb = cb
    return () => {}
  }),
  onAgentDone: vi.fn(async (cb: () => void) => {
    h.agentDoneCb = cb
    return () => {}
  }),
  onAgentError: vi.fn(async () => () => {}),
  onFileDrop: vi.fn(async (cb: (e: FileDropEvent) => void) => {
    h.dropCb = cb
    return () => {}
  }),
  getUiPrefs: vi
    .fn()
    .mockResolvedValue({ language: null, sidebarCollapsed: false, historyCollapsed: false }),
  setUiPrefs: vi.fn(async (prefs: unknown) => prefs),
  listNotes: vi.fn().mockResolvedValue([]),
  createNote: vi.fn(),
  readNote: vi.fn(),
  writeNote: vi.fn(),
  deleteNote: vi.fn().mockResolvedValue(undefined),
  listProjectFiles: vi.fn().mockResolvedValue([]),
  uploadProjectFile: vi.fn(),
  deleteProjectFile: vi.fn().mockResolvedValue(undefined),
  pickFiles: vi.fn().mockResolvedValue([]),
  listProjects: vi.fn(),
  applyDefaultModels: vi.fn().mockRejectedValue({ code: 'network', message: 'offline' }),
  setActiveProject: vi.fn(),
  updateProject: vi.fn(),
  listChats: vi.fn().mockResolvedValue([]),
  newChat: vi.fn(async (projectId: string) => ({
    id: 'c-new',
    projectId,
    title: '',
    createdAt: '2026-09-10T00:00:00Z',
    updatedAt: '2026-09-10T00:00:00Z',
    assistantId: null,
    messages: [],
  })),
  loadChat: vi.fn(),
  saveChat: vi.fn().mockResolvedValue(undefined),
  deleteChat: vi.fn().mockResolvedValue(undefined),
  getStudioTiles: vi.fn().mockResolvedValue([]),
  setStudioTiles: vi.fn(async (tiles: string[]) => tiles),
  sendChat: vi.fn().mockResolvedValue(undefined),
  sendAgentChat: vi.fn().mockResolvedValue(undefined),
  sendSiteChat: vi.fn().mockResolvedValue(undefined),
  readSite: vi.fn(),
  readSitePreview: vi.fn().mockResolvedValue(''),
  openSite: vi.fn(),
  classifyGeneration: vi.fn().mockResolvedValue(null),
  generateAndAttach: vi.fn(),
  saveTextArtifact: vi.fn(),
  attachLocalArtifact: vi.fn(),
  localFileUrl: vi.fn((path: string) => path),
  readOutHtml: vi.fn(async () => ''),
  listAssistants: vi.fn().mockResolvedValue([]),
  getModelCatalog: vi.fn(),
  cancelChat: vi.fn().mockResolvedValue(undefined),
  listSkills: vi.fn().mockResolvedValue([]),
  researchCapabilities: vi.fn().mockResolvedValue(null),
  onResearchEvent: vi.fn(async () => () => {}),
  researchTakeOpen: vi.fn().mockResolvedValue(null),
  researchAttach: vi.fn().mockResolvedValue(undefined),
  getExecutionConsent: vi.fn().mockResolvedValue(false),
  setExecutionConsent: vi.fn().mockResolvedValue(undefined),
  revealPath: vi.fn().mockResolvedValue(undefined),
  getStatus: vi.fn().mockResolvedValue({
    paired: false,
    apiBaseUrl: null,
    deviceId: null,
    keyBackend: 'memory',
    keyIsPlaintext: false,
  }),
  asCommandError: (e: unknown) =>
    e && typeof e === 'object' && 'code' in e ? e : { code: 'unexpected', message: String(e) },
}))

// The real editor pulls in Milkdown; the chat tests only care that a note opens.
vi.mock('@/components/NoteEditor.vue', () => ({
  __esModule: true,
  default: {
    name: 'NoteEditor',
    props: ['note', 'draft', 'dirty', 'saving'],
    emits: ['edit', 'delete', 'reveal'],
    template: '<div data-testid="note-editor">{{ note.title }}</div>',
  },
}))

import ChatView from '@/views/ChatView.vue'
import * as api from '@/services/tauri'
import type {
  CatalogEntry,
  FileDropEvent,
  ModelCatalog,
  Project,
  SiteView,
  Skill,
  TurnStepEvent,
} from '@/services/tauri'
import { useProjectsStore } from '@/stores/projects'
import { useUiStore } from '@/stores/ui'

function project(id: string, name: string, chat: string): Project {
  return {
    id,
    slug: name.toLowerCase(),
    name,
    kind: 'project',
    createdAt: '2026-09-10T00:00:00Z',
    updatedAt: '2026-09-10T00:00:00Z',
    dictationLanguage: 'en',
    defaultAssistantId: null,
    assistantIds: [],
    enabledSkills: [],
    models: {
      chat,
      voice: '',
      speak: '',
      vision: '',
      image: '',
      video: '',
      embed: '',
      docs: '',
      chatLegacyProviderId: null,
    },
    knowledgeFolder: `DESKTOP:${id}`,
    webSearch: false,
    projectDir: `/home/u/Synaplan/projects/${name.toLowerCase()}`,
    notesDir: `/home/u/Synaplan/projects/${name.toLowerCase()}/notes`,
    outDir: `/home/u/Synaplan/projects/${name.toLowerCase()}/out`,
  }
}

const withModel = project('p1', 'Work', 'openai:gpt-4o-mini:chat')
// The project overlay: only these installed skills may run in this project.
withModel.enabledSkills = [
  'email-draft',
  'calendar-event',
  'vcard',
  'docx',
  'xlsx',
  'slides',
  'pptx',
  'invoice',
  'chart',
]
const withoutModel = project('p2', 'Bare', '')

function skill(name: string, extra: Partial<Skill> = {}): Skill {
  return {
    name,
    description: name,
    dir: `/tmp/${name}`,
    bundled: true,
    enabled: true,
    source: 'bundled',
    license: 'Apache-2.0',
    compatibilityWarning: false,
    allowUnattended: false,
    blocked: false,
    blockedReason: null,
    version: null,
    url: null,
    sha: null,
    needsPython: true,
    needsNode: false,
    needsLibreoffice: false,
    pythonImports: [],
    ...extra,
  }
}

/**
 * The Pinia of the view under test. A test asks for a store with it, never
 * through the active Pinia: that one is shared by the whole file, and any
 * store function that runs moves it.
 */
let pinia: Pinia

async function factory(
  active: Project = withModel,
  projects: Project[] = [withModel, withoutModel],
) {
  pinia = createPinia()
  setActivePinia(pinia)
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  vi.mocked(api.listProjects).mockResolvedValue({
    projects,
    activeId: active.id,
    personalId: projects[0].id,
  })
  const store = useProjectsStore(pinia)
  await store.load()
  return mount(ChatView, {
    global: { plugins: [pinia, i18n], stubs: { DictationButton: DictationStub } },
  })
}

/** Stands in for the real mic button: the test emits the take events itself. */
const DictationStub = {
  name: 'DictationButton',
  props: ['projectId', 'disabled'],
  emits: ['start', 'interim', 'done', 'error'],
  template: '<button type="button" data-testid="dictation-toggle"></button>',
}

/**
 * How long a test waits for the chat view to follow; far more than it needs.
 * It stays under the time a whole test may take, so a view that never follows
 * fails with the expectation it missed and not with a bare timeout.
 */
const FOLLOW = { timeout: 3000 }

function composerText(wrapper: Awaited<ReturnType<typeof factory>>): string {
  return (wrapper.find('textarea').element as HTMLTextAreaElement).value
}

/**
 * Switch the project and wait until the chat view has followed.
 *
 * The view stops a take, clears the open thread, puts the draft of the old
 * project away and brings back the one of the new project, across several
 * awaited steps. One flushPromises() was not always enough for that on a busy
 * CI runner. The composer shows when the view is done: it holds `draft`, the
 * text the new project had in its box. Where the box would look the same
 * before and after, a line is typed first so the change can be seen.
 */
async function switchProject(
  wrapper: Awaited<ReturnType<typeof factory>>,
  id: string,
  draft = '',
): Promise<void> {
  if (composerText(wrapper) === draft) {
    await wrapper.find('textarea').setValue(`left behind on the way to ${id}`)
  }
  await useProjectsStore(pinia).select(id)
  await vi.waitFor(() => expect(composerText(wrapper)).toBe(draft), FOLLOW)
}

describe('ChatView', () => {
  beforeEach(() => {
    vi.mocked(api.sendChat).mockClear()
    vi.mocked(api.sendAgentChat).mockClear()
    vi.mocked(api.sendSiteChat).mockClear()
    vi.mocked(api.readSite).mockReset()
    vi.mocked(api.openSite).mockReset()
    // Most tests run against a workspace that has sent no model list.
    vi.mocked(api.getModelCatalog).mockReset()
    vi.mocked(api.getModelCatalog).mockRejectedValue({ code: 'network', message: 'offline' })
    vi.mocked(api.classifyGeneration).mockReset()
    vi.mocked(api.classifyGeneration).mockResolvedValue(null)
    vi.mocked(api.generateAndAttach).mockReset()
    vi.mocked(api.saveTextArtifact).mockReset()
    vi.mocked(api.getExecutionConsent).mockReset()
    vi.mocked(api.getExecutionConsent).mockResolvedValue(false)
    vi.mocked(api.saveChat).mockClear()
    vi.mocked(api.newChat).mockClear()
    vi.mocked(api.listChats).mockResolvedValue([])
    vi.mocked(api.listSkills).mockResolvedValue([])
    vi.mocked(api.getStudioTiles).mockResolvedValue([])
    vi.mocked(api.setStudioTiles).mockClear()
    vi.mocked(api.listNotes).mockReset()
    vi.mocked(api.listNotes).mockResolvedValue([])
    vi.mocked(api.listProjectFiles).mockReset()
    vi.mocked(api.listProjectFiles).mockResolvedValue([])
    vi.mocked(api.pickFiles).mockReset()
    vi.mocked(api.pickFiles).mockResolvedValue([])
    vi.mocked(api.uploadProjectFile).mockReset()
    vi.mocked(api.createNote).mockReset()
    h.dropCb = null
  })

  it('opens on the project with a welcome card and pills that count chats, notes and files', async () => {
    vi.mocked(api.listChats).mockResolvedValue([
      {
        id: 'c1',
        projectId: 'p1',
        title: 'Plan the trip',
        createdAt: '2026-09-10T00:00:00Z',
        updatedAt: '2026-09-10T00:00:00Z',
        messageCount: 4,
        assistantId: null,
      },
    ])
    vi.mocked(api.listNotes).mockResolvedValue([
      { name: 'ideas.md', title: 'Ideas', updatedAt: '2026-09-10T00:00:00Z', size: 12 },
      { name: 'todo.md', title: 'To do', updatedAt: '2026-09-09T00:00:00Z', size: 12 },
    ])
    vi.mocked(api.listProjectFiles).mockResolvedValue([
      { id: 1, name: 'a.pdf', size: 10, state: 'ready', detail: null, uploadedAt: '' },
      { id: 2, name: 'b.pdf', size: 10, state: 'indexing', detail: null, uploadedAt: '' },
      { id: 3, name: 'c.pdf', size: 10, state: 'ready', detail: null, uploadedAt: '' },
    ])
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.get('h1').text()).toBe('Work')
    expect(wrapper.get('[data-testid="chat-welcome"]').text()).toContain(
      'This is your Work project',
    )
    expect(wrapper.get('[data-testid="pill-chats"]').text()).toContain('1 chat')
    expect(wrapper.get('[data-testid="pill-notes"]').text()).toContain('2 notes')
    expect(wrapper.get('[data-testid="pill-files"]').text()).toContain('3 files')
    // History groups by day and says how long each chat is.
    expect(wrapper.get('[data-testid="chat-threads"]').text()).toContain('Plan the trip')
    expect(wrapper.get('[data-testid="chat-threads"]').text()).toContain('4 messages')

    // The side panel is closed until a pill asks for it.
    expect(wrapper.find('[data-testid="project-panel"]').exists()).toBe(false)
    await wrapper.get('[data-testid="pill-notes"]').trigger('click')
    expect(wrapper.get('[data-testid="project-panel"]').text()).toContain('Ideas')
    expect(wrapper.get('[data-testid="project-panel"]').text()).toContain('To do')
    await wrapper.get('[data-testid="panel-tab-files"]').trigger('click')
    expect(wrapper.get('[data-testid="project-panel"]').text()).toContain('a.pdf')
    expect(wrapper.get('[data-testid="panel-file-2"]').text()).toContain('Indexing')
    await wrapper.get('[data-testid="panel-close"]').trigger('click')
    expect(wrapper.find('[data-testid="project-panel"]').exists()).toBe(false)
  })

  it('adds files to the project straight from the composer', async () => {
    const indexed = {
      ...withModel,
      models: { ...withModel.models, embed: 'ollama:bge-m3:vectorize' },
    }
    vi.mocked(api.pickFiles).mockResolvedValue(['/home/u/Documents/report.pdf'])
    vi.mocked(api.uploadProjectFile).mockResolvedValue({
      id: 11,
      name: 'report.pdf',
      size: 2048,
      state: 'sent',
      detail: null,
      uploadedAt: '2026-09-10T10:00:00Z',
    })
    const wrapper = await factory(indexed, [indexed])
    await flushPromises()

    await wrapper.get('[data-testid="composer-add-files"]').trigger('click')
    await flushPromises()

    expect(api.uploadProjectFile).toHaveBeenCalledWith('p1', '/home/u/Documents/report.pdf')
    expect(wrapper.get('[data-testid="pill-files"]').text()).toContain('1 file')
    expect(wrapper.get('[data-testid="panel-file-11"]').text()).toContain('report.pdf')
    expect(wrapper.text()).not.toMatch(/DESKTOP:|group_key|VECTORIZE/)
  })

  it('takes a drop anywhere over the chat, but only while Chat is on screen', async () => {
    const indexed = {
      ...withModel,
      models: { ...withModel.models, embed: 'ollama:bge-m3:vectorize' },
    }
    vi.mocked(api.uploadProjectFile).mockResolvedValue({
      id: 12,
      name: 'notes.docx',
      size: 2048,
      state: 'sent',
      detail: null,
      uploadedAt: '2026-09-10T10:00:00Z',
    })
    const wrapper = await factory(indexed, [indexed])
    await flushPromises()

    h.dropCb?.({ type: 'enter', paths: ['/home/u/Documents/notes.docx'] })
    await flushPromises()
    expect(wrapper.get('[data-testid="chat-drop-overlay"]').text()).toContain('Work')
    h.dropCb?.({ type: 'drop', paths: ['/home/u/Documents/notes.docx'] })
    await flushPromises()
    expect(api.uploadProjectFile).toHaveBeenCalledWith('p1', '/home/u/Documents/notes.docx')
    expect(wrapper.find('[data-testid="chat-drop-overlay"]').exists()).toBe(false)

    useUiStore(pinia).setView('files')
    h.dropCb?.({ type: 'drop', paths: ['/home/u/Documents/other.docx'] })
    await flushPromises()
    expect(api.uploadProjectFile).toHaveBeenCalledTimes(1)
  })

  it('adds files even when the project has no Embed pick', async () => {
    vi.mocked(api.pickFiles).mockResolvedValue(['/home/u/Documents/notes.docx'])
    vi.mocked(api.uploadProjectFile).mockResolvedValue({
      id: 13,
      name: 'notes.docx',
      size: 2048,
      state: 'sent',
      detail: null,
      uploadedAt: '2026-09-10T10:00:00Z',
    })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-testid="composer-add-files"]').trigger('click')
    await flushPromises()

    expect(api.pickFiles).toHaveBeenCalled()
    expect(api.uploadProjectFile).toHaveBeenCalledWith('p1', '/home/u/Documents/notes.docx')
    expect(wrapper.find('[data-testid="panel-embed-unset"]').exists()).toBe(false)
  })

  it('writes a new note from the composer and opens it next to the chat', async () => {
    vi.mocked(api.createNote).mockResolvedValue({
      name: '2026-09-10-note.md',
      title: '',
      updatedAt: '2026-09-10T00:00:00Z',
      content: '',
      path: '/home/u/Synaplan/projects/work/notes/2026-09-10-note.md',
    })
    vi.mocked(api.listNotes)
      .mockResolvedValueOnce([])
      .mockResolvedValue([
        { name: '2026-09-10-note.md', title: '', updatedAt: '2026-09-10T00:00:00Z', size: 0 },
      ])
    const wrapper = await factory()
    await flushPromises()
    expect(wrapper.get('[data-testid="pill-notes"]').text()).toContain('0 notes')

    await wrapper.get('[data-testid="composer-new-note"]').trigger('click')
    await flushPromises()

    expect(api.createNote).toHaveBeenCalledWith('p1')
    expect(
      wrapper.get('[data-testid="project-panel"]').find('[data-testid="note-editor"]').exists(),
    ).toBe(true)
    expect(wrapper.get('[data-testid="pill-notes"]').text()).toContain('1 note')

    await wrapper.get('[data-testid="panel-note-back"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="note-editor"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="panel-new-note"]').exists()).toBe(true)
  })

  it('keeps an answer as a note with one click, and the note remembers the chat', async () => {
    vi.mocked(api.createNote).mockResolvedValue({
      name: '2026-09-10-1200.md',
      title: '',
      updatedAt: '2026-09-10T12:00:00Z',
      content: '',
      path: '/home/u/Synaplan/projects/work/notes/2026-09-10-1200.md',
    })
    vi.mocked(api.writeNote).mockReset().mockResolvedValue({
      name: '2026-09-10-1200.md',
      title: 'Volcanoes',
      updatedAt: '2026-09-10T12:00:00Z',
      size: 60,
    })
    vi.mocked(api.listNotes)
      .mockResolvedValueOnce([])
      .mockResolvedValue([
        {
          name: '2026-09-10-1200.md',
          title: 'Volcanoes',
          updatedAt: '2026-09-10T12:00:00Z',
          size: 60,
        },
      ])
    vi.mocked(api.readNote).mockResolvedValue({
      name: '2026-09-10-1200.md',
      title: 'Volcanoes',
      updatedAt: '2026-09-10T12:00:00Z',
      content: '# Volcanoes',
      path: '/home/u/Synaplan/projects/work/notes/2026-09-10-1200.md',
    })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('What is a volcano?')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.tokenCb?.('Volcanoes\nA volcano is a mountain that erupts.')
    h.doneCb?.()
    await flushPromises()

    await wrapper.get('[data-testid="msg-keep-1"]').trigger('click')
    await flushPromises()

    const [projectId, name, content] = vi.mocked(api.writeNote).mock.calls[0]
    expect(projectId).toBe('p1')
    expect(name).toBe('2026-09-10-1200.md')
    expect(content).toContain('# Volcanoes\n\nA volcano is a mountain that erupts.')
    expect(content).toContain('Kept from the chat')
    expect(wrapper.get('[data-testid="pill-notes"]').text()).toContain('1 note')
    expect(wrapper.find('[data-testid="msg-keep-1"]').exists()).toBe(false)

    // The kept answer links to its note.
    await wrapper.get('[data-testid="msg-kept-1"]').trigger('click')
    await flushPromises()
    expect(api.readNote).toHaveBeenCalledWith('p1', '2026-09-10-1200.md')
    expect(wrapper.get('[data-testid="project-panel"]').text()).toContain('Volcanoes')
  })

  it('the composer note button keeps typed text as a note instead of sending it', async () => {
    vi.mocked(api.createNote).mockResolvedValue({
      name: '2026-09-10-1201.md',
      title: '',
      updatedAt: '2026-09-10T12:01:00Z',
      content: '',
      path: '/home/u/Synaplan/projects/work/notes/2026-09-10-1201.md',
    })
    vi.mocked(api.writeNote).mockReset().mockResolvedValue({
      name: '2026-09-10-1201.md',
      title: 'Bring the permission slip',
      updatedAt: '2026-09-10T12:01:00Z',
      size: 30,
    })
    const wrapper = await factory()
    await flushPromises()

    const textarea = wrapper.find('textarea')
    await textarea.setValue('Bring the permission slip\nMonday, before class')
    const noteButton = wrapper.get('[data-testid="composer-new-note"]')
    expect(noteButton.attributes('title')).toContain('Keep this text')
    await noteButton.trigger('click')
    await flushPromises()

    expect(api.writeNote).toHaveBeenCalledWith(
      'p1',
      '2026-09-10-1201.md',
      '# Bring the permission slip\n\nMonday, before class',
    )
    expect(api.sendChat).not.toHaveBeenCalled()
    expect((textarea.element as HTMLTextAreaElement).value).toBe('')
    // Nothing was opened: the user keeps chatting.
    expect(wrapper.find('[data-testid="project-panel"]').exists()).toBe(false)
    expect(noteButton.attributes('title')).toContain('Write a new note')
  })

  it('the panel is one list: notes and files together, newest first, one search box', async () => {
    vi.mocked(api.listNotes).mockResolvedValue([
      { name: 'ideas.md', title: 'Trip ideas', updatedAt: '2026-09-09T00:00:00Z', size: 12 },
      { name: 'packing.md', title: 'Packing list', updatedAt: '2026-09-11T00:00:00Z', size: 12 },
    ])
    vi.mocked(api.listProjectFiles).mockResolvedValue([
      {
        id: 1,
        name: 'hotel-booking.pdf',
        size: 10,
        state: 'ready',
        detail: null,
        uploadedAt: '2026-09-10T00:00:00Z',
      },
    ])
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-testid="pill-notes"]').trigger('click')
    await wrapper.get('[data-testid="panel-tab-all"]').trigger('click')
    const titles = wrapper.findAll('.row-title').map((el) => el.text())
    expect(titles).toEqual(['Packing list', 'hotel-booking.pdf', 'Trip ideas'])

    await wrapper.get('[data-testid="panel-search"]').setValue('hotel')
    expect(wrapper.findAll('.row-title').map((el) => el.text())).toEqual(['hotel-booking.pdf'])

    await wrapper.get('[data-testid="panel-search"]').setValue('zzz')
    expect(wrapper.get('[data-testid="panel-empty"]').text()).toContain('Nothing matches')

    await wrapper.get('[data-testid="panel-search"]').setValue('')
    await wrapper.get('[data-testid="panel-tab-notes"]').trigger('click')
    expect(wrapper.findAll('.row-title').map((el) => el.text())).toEqual([
      'Packing list',
      'Trip ideas',
    ])
  })

  it('renders streamed tokens into an assistant message', async () => {
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    h.tokenCb?.('PO')
    h.tokenCb?.('NG')
    await flushPromises()

    expect(wrapper.text()).toContain('PONG')
  })

  it('shows the steps of a turn while it runs and folds them into one line when it is done', async () => {
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    // The wait is never silent, and it has one voice: the steps, not a second card.
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain(
      'Sending your question to the model',
    )
    expect(wrapper.find('[data-testid="chat-activity"]').exists()).toBe(false)

    h.stepCb?.({ kind: 'ask', phase: 'start' })
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'think', phase: 'start' })
    h.thinkingCb?.('Weighing two readings.')
    await flushPromises()
    const live = wrapper.get('[data-testid="turn-step-list"]')
    expect(live.findAll('li')).toHaveLength(2)
    expect(live.text()).toContain('Question sent')
    expect(live.text()).toContain('Thinking it through')
    expect(wrapper.get('[data-testid="turn-thinking"]').text()).toBe('Weighing two readings.')

    h.stepCb?.({ kind: 'think', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'answer', phase: 'start' })
    h.tokenCb?.('PONG')
    await flushPromises()
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain('Writing the answer')

    h.doneCb?.()
    await flushPromises()
    expect(wrapper.find('[data-testid="turn-step-list"]').exists()).toBe(false)
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('gpt-4o-mini')
    expect(receipt.text()).toContain('Thought it through')
    await receipt.trigger('click')
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain('Wrote the answer')

    // The steps are kept with the answer; what the model thought is not.
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1]
    expect(saved?.steps?.map((step) => [step.kind, step.status])).toEqual([
      ['ask', 'ok'],
      ['think', 'ok'],
      ['answer', 'ok'],
    ])
    expect(typeof saved?.elapsedMs).toBe('number')
    expect(JSON.stringify(saved)).not.toContain('Weighing two readings')
  })

  it('says what Synaplan looks up while a web turn runs, and names a search that failed', async () => {
    const web = { ...withModel, webSearch: true }
    const wrapper = await factory(web, [web])
    await flushPromises()

    await wrapper.find('textarea').setValue('What is the current Node LTS?')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'web_search', phase: 'start', detail: 'node lts release' })
    await flushPromises()
    const live = wrapper.get('[data-testid="turn-step-list"]')
    expect(live.text()).toContain('Searching the web')
    expect(live.text()).toContain('node lts release')

    h.stepCb?.({ kind: 'web_search', phase: 'end', ok: false })
    await flushPromises()
    // Between two steps the turn still runs, and says so.
    expect(wrapper.find('[data-testid="turn-steps-working"]').exists()).toBe(true)

    h.stepCb?.({ kind: 'answer', phase: 'start' })
    h.tokenCb?.('Node 24 is the current LTS.')
    h.doneCb?.()
    await flushPromises()
    // The only search did not work: the line does not claim that the web was searched.
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).not.toContain('Searched the web')
    expect(receipt.text()).toContain('Did not work: 1')
    await receipt.trigger('click')
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain('did not work')
  })

  it('marks the running step as failed when the turn fails, and leaves none running', async () => {
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.errorCb?.({ code: 'unreachable', message: 'offline' })
    await flushPromises()

    expect(wrapper.find('.spinner').exists()).toBe(false)
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('Did not finish')
    await receipt.trigger('click')
    const list = wrapper.get('[data-testid="turn-step-list"]')
    expect(list.findAll('li.error')).toHaveLength(1)
    expect(list.text()).toContain('did not work')
    expect(vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1].outcome).toBe('failed')

    // A step that arrives after the end belongs to no turn.
    h.stepCb?.({ kind: 'answer', phase: 'start' })
    await flushPromises()
    expect(wrapper.find('.spinner').exists()).toBe(false)

    // The next question does not send the answer that never got a word.
    await wrapper.find('textarea').setValue('Ping again')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    const wire = vi.mocked(api.sendChat).mock.calls.at(-1)?.[1] ?? []
    expect(wire.map((message) => message.role)).toEqual(['user', 'user'])
  })

  it('keeps a turn the app refused to send, with its step and its outcome', async () => {
    // The call fails and no failure event comes with it.
    vi.mocked(api.sendChat).mockRejectedValueOnce({ code: 'not_paired', message: 'not paired' })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    expect(wrapper.find('.spinner').exists()).toBe(false)
    expect(wrapper.get('[data-testid="turn-receipt"]').text()).toContain('Did not finish')
    // It is on disk, so the chat reads the same when it is opened again.
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1]
    expect(saved?.outcome).toBe('failed')
    expect(saved?.steps?.map((step) => [step.kind, step.status])).toEqual([['ask', 'error']])
    expect(saved?.elapsedMs).toBeGreaterThanOrEqual(0)
  })

  it('says that a turn did not finish when it fails between two steps', async () => {
    const web = { ...withModel, webSearch: true }
    const wrapper = await factory(web, [web])
    await flushPromises()

    await wrapper.find('textarea').setValue('What is the current Node LTS?')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'web_search', phase: 'start', detail: 'node lts release' })
    h.stepCb?.({ kind: 'web_search', phase: 'end', ok: true })
    await flushPromises()
    // The failure is reported twice, as the app does: once as an event, once by the call.
    h.errorCb?.({ code: 'unreachable', message: 'offline' })
    h.errorCb?.({ code: 'unreachable', message: 'offline' })
    await flushPromises()

    // Every step it got to worked, so no step is blamed; the line still does not say "all well".
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('Searched the web · Did not finish')
    expect(wrapper.get('.receipt-mark').classes()).toContain('failed')
    await receipt.trigger('click')
    expect(wrapper.get('[data-testid="turn-step-list"]').findAll('li.error')).toHaveLength(0)
    expect(wrapper.find('.spinner').exists()).toBe(false)
  })

  it('shows a turn the person stopped as stopped, not as done', async () => {
    // The send call of a running turn is still open, as in the app.
    let sendReturns: () => void = () => {}
    vi.mocked(api.sendChat).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          sendReturns = resolve
        }),
    )
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Find the termination clause')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'knowledge_search', phase: 'start', detail: 'termination clause' })
    await flushPromises()
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain(
      'Searching your project files',
    )

    await wrapper.get('.composer button.btn-ghost').trigger('click')
    expect(api.cancelChat).toHaveBeenCalled()
    await flushPromises()
    // Until the app has let go of the turn, it is not over.
    expect(wrapper.find('.spinner').exists()).toBe(true)

    // From the click on Stop the app reports nothing of the turn, its end
    // included. The send call returns, and that ends the turn.
    sendReturns()
    await flushPromises()

    expect(wrapper.find('.spinner').exists()).toBe(false)
    expect(wrapper.find('.composer button.btn-ghost').exists()).toBe(false)
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('Stopped')
    expect(receipt.text()).not.toContain('Searched your project files')
    expect(wrapper.get('.receipt-mark').classes()).toContain('stopped')
    await receipt.trigger('click')
    const row = wrapper.get('[data-testid="turn-step-list"]').get('li.stopped')
    expect(row.text()).toContain('Searching your project files')
    expect(row.text()).toContain('stopped')

    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1]
    expect(saved?.outcome).toBe('stopped')
    expect(saved?.steps?.map((step) => [step.kind, step.status])).toEqual([
      ['ask', 'ok'],
      ['knowledge_search', 'stopped'],
    ])

    // The next turn starts clean: it is not "stopped" because the last one was.
    await wrapper.find('textarea').setValue('And the notice period?')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'answer', phase: 'start' })
    h.tokenCb?.('Three months.')
    h.doneCb?.()
    await flushPromises()
    const receipts = wrapper.findAll('[data-testid="turn-receipt"]')
    expect(receipts).toHaveLength(2)
    expect(receipts[1].text()).not.toContain('Stopped')
    expect(vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[3].outcome).toBeUndefined()
  })

  it.each([
    ['a question for the model', null],
    ['a picture to make', 'image'],
  ] as const)('sends nothing when Stop comes before %s has gone out', async (_what, kind) => {
    // The question is still being read when the person presses Stop.
    let read: () => void = () => {}
    vi.mocked(api.classifyGeneration).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          read = () => resolve(kind)
        }),
    )
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Find the termination clause')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    await wrapper.get('.composer button.btn-ghost').trigger('click')
    expect(api.cancelChat).toHaveBeenCalled()
    read()
    await flushPromises()

    expect(api.sendChat).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect(api.generateAndAttach).not.toHaveBeenCalled()
    // The turn is over for the person: the composer is free, the answer says why.
    expect(wrapper.find('.spinner').exists()).toBe(false)
    expect(wrapper.find('.composer button.btn-ghost').exists()).toBe(false)
    expect(wrapper.get('[data-testid="turn-receipt"]').text()).toContain('Stopped')
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages
    expect(saved?.[0].content).toBe('Find the termination clause')
    expect(saved?.[1].outcome).toBe('stopped')
  })

  it('shows each stretch of thinking with its own words', async () => {
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'think', phase: 'start' })
    h.thinkingCb?.('Weighing two readings.')
    h.stepCb?.({ kind: 'think', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'web_search', phase: 'start', detail: 'notice period' })
    h.stepCb?.({ kind: 'web_search', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'think', phase: 'start' })
    await flushPromises()
    // A stretch whose words the model keeps to itself shows none of the last one.
    expect(wrapper.find('[data-testid="turn-thinking"]').exists()).toBe(false)

    h.thinkingCb?.('Now the dates.')
    await flushPromises()
    expect(wrapper.get('[data-testid="turn-thinking"]').text()).toBe('Now the dates.')
  })

  it('shows a file a step wrote as a card, for a skill turn too', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.getExecutionConsent).mockResolvedValue(true)
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Write report.md into the out folder')
    await wrapper.find('button.btn-primary').trigger('click')
    await vi.waitFor(() => expect(api.sendAgentChat).toHaveBeenCalled(), FOLLOW)

    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'answer', phase: 'start' })
    // One line break at the end is not yet a paragraph of its own.
    h.agentTextCb?.('I will write the report.\n')
    h.stepCb?.({ kind: 'answer', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'write_file', phase: 'start', detail: 'report.md' })
    await flushPromises()
    const live = wrapper.get('[data-testid="turn-step-list"]')
    expect(live.text()).toContain('Writing a file')
    expect(live.text()).toContain('report.md')

    h.stepCb?.({ kind: 'write_file', phase: 'end', ok: true, artifact: '/home/u/out/report.md' })
    h.stepCb?.({ kind: 'answer', phase: 'start' })
    h.agentTextCb?.('Saved.')
    h.agentDoneCb?.()
    await flushPromises()
    expect(wrapper.get('.artifact-name').text()).toBe('report.md')
    expect(wrapper.get('[data-testid="turn-receipt"]').text()).toContain('Wrote a file')
    // What the model says after a step starts a new paragraph.
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1]
    expect(saved?.content).toBe('I will write the report.\n\nSaved.')
    expect(wrapper.findAll('.msg.assistant .msg-body p')).toHaveLength(2)
  })

  /** A site as the app reports it at the end of a turn. */
  function builtSite(over: Partial<SiteView> = {}): SiteView {
    const folder = '/home/u/Synaplan/projects/work/out/sites/furniture-like-tiffany'
    return {
      folder,
      mayOpen: true,
      index: `${folder}/index.html`,
      title: 'Maison Furniture',
      pages: [
        { file: 'index.html', title: 'Maison Furniture' },
        { file: 'collection.html', title: 'The collection' },
        { file: 'contact.html', title: 'Contact' },
      ],
      broken: [],
      remote: [],
      script: [],
      modules: [],
      sealed: true,
      ...over,
    }
  }

  /** Type a message and send it. A site card has a button of its own, so the last one is the composer's. */
  async function say(wrapper: Awaited<ReturnType<typeof factory>>, text: string): Promise<void> {
    await wrapper.find('textarea').setValue(text)
    await wrapper.findAll('button.btn-primary').at(-1)?.trigger('click')
  }

  /** Ask for a website and let the turn end with `view`. */
  async function buildSite(wrapper: Awaited<ReturnType<typeof factory>>, view: SiteView) {
    vi.mocked(api.classifyGeneration).mockResolvedValue('site')
    vi.mocked(api.readSite).mockResolvedValue(view)
    vi.mocked(api.openSite).mockResolvedValue(view)
    await say(wrapper, 'Create a website, that looks like Tiffany.com but sells furniture')
    await vi.waitFor(() => expect(api.sendSiteChat).toHaveBeenCalled(), FOLLOW)
    h.stepCb?.({ kind: 'ask', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'write_file', phase: 'start', detail: 'index.html' })
    h.stepCb?.({ kind: 'write_file', phase: 'end', ok: true })
    h.stepCb?.({ kind: 'check_site', phase: 'start' })
    await flushPromises()
    expect(wrapper.get('[data-testid="turn-step-list"]').text()).toContain('Checking the website')
    h.stepCb?.({ kind: 'check_site', phase: 'end', ok: true })
    h.agentTextCb?.('The site is ready.')
    h.siteCb?.(view)
    h.agentDoneCb?.()
    await flushPromises()
    vi.mocked(api.classifyGeneration).mockResolvedValue(null)
  }

  it('builds a website in a turn of its own, shows it as one card and opens it in the browser', async () => {
    const wrapper = await factory()
    await flushPromises()
    const view = builtSite()

    await buildSite(wrapper, view)

    // A new site: no earlier one is named, and no skill turn or chat turn ran.
    expect(api.sendSiteChat).toHaveBeenCalledWith(
      'p1',
      [
        {
          role: 'user',
          content: 'Create a website, that looks like Tiffany.com but sells furniture',
        },
      ],
      null,
      null,
    )
    expect(api.sendChat).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()

    // The app opens it: once, through the command that reads the files again.
    expect(api.openSite).toHaveBeenCalledTimes(1)
    expect(api.openSite).toHaveBeenCalledWith(view.index)

    // One card for the site, none for each page.
    const card = wrapper.get('[data-testid="site-card-0"]')
    expect(card.text()).toContain('Maison Furniture')
    expect(card.text()).toContain('3 pages')
    expect(card.text()).toContain('The collection')
    expect(wrapper.find('.artifact-card').exists()).toBe(false)
    expect(wrapper.get('[data-testid="turn-receipt"]').text()).toContain('Checked the website')

    // The chat keeps the card, so the site is there when the chat is opened again.
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0].messages[1]
    expect(saved?.artifacts).toEqual([{ path: view.index, name: 'Maison Furniture', kind: 'site' }])
  })

  it('never opens a site the app says may not open, and names what is in the way', async () => {
    const wrapper = await factory()
    await flushPromises()

    await buildSite(
      wrapper,
      builtSite({
        mayOpen: false,
        remote: [{ file: 'index.html', found: 'https://fonts.example.com/serif.css' }],
      }),
    )

    expect(api.openSite).not.toHaveBeenCalled()
    const card = wrapper.get('[data-testid="site-card-0"]')
    expect(card.get('[data-testid="site-blocked"]').text()).toContain(
      'index.html would load from outside the folder: https://fonts.example.com/serif.css',
    )
    expect(card.get('[data-testid="site-open-0"]').attributes('disabled')).toBeDefined()
  })

  it('leaves a finished site closed when the person turned opening off', async () => {
    const wrapper = await factory()
    await flushPromises()
    useUiStore(pinia).sitesStayClosed = true
    const view = builtSite()

    await buildSite(wrapper, view)

    expect(api.openSite).not.toHaveBeenCalled()
    // The card opens it on a click.
    await wrapper.get('[data-testid="site-open-0"]').trigger('click')
    await flushPromises()
    expect(api.openSite).toHaveBeenCalledTimes(1)
    expect(api.openSite).toHaveBeenCalledWith(view.index)
  })

  it('takes the next message as a change of the site this chat built', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.getExecutionConsent).mockResolvedValue(true)
    const wrapper = await factory()
    await flushPromises()
    const view = builtSite()
    await buildSite(wrapper, view)
    vi.mocked(api.sendSiteChat).mockClear()
    vi.mocked(api.openSite).mockClear()

    await say(wrapper, 'Make the headline larger and add a page about the workshop')
    await vi.waitFor(() => expect(api.sendSiteChat).toHaveBeenCalled(), FOLLOW)

    // The site is named by the path of its card, and the chat so far goes along.
    const [project, wire, assistant, site] = vi.mocked(api.sendSiteChat).mock.calls[0]
    expect(project).toBe('p1')
    expect(assistant).toBeNull()
    expect(site).toBe(view.index)
    expect(wire.at(-1)).toEqual({
      role: 'user',
      content: 'Make the headline larger and add a page about the workshop',
    })
    expect(api.sendChat).not.toHaveBeenCalled()

    // The changed site is shown under the new answer and opened again.
    h.siteCb?.(view)
    h.agentDoneCb?.()
    await flushPromises()
    expect(api.openSite).toHaveBeenCalledTimes(1)
    expect(wrapper.findAll('[data-testid^="site-card-"]')).toHaveLength(2)

    // A file that is no page of the site is read by a file turn, as in any chat.
    vi.mocked(api.sendSiteChat).mockClear()
    await say(wrapper, 'Summarise report.pdf')
    await vi.waitFor(() => expect(api.sendAgentChat).toHaveBeenCalled(), FOLLOW)
    expect(api.sendSiteChat).not.toHaveBeenCalled()
  })

  it('changes the site this chat built when the message speaks of "the website"', async () => {
    const wrapper = await factory()
    await flushPromises()
    const view = builtSite()
    await buildSite(wrapper, view)
    vi.mocked(api.sendSiteChat).mockClear()

    // The app reads "the website" as the one that is there, not as another one.
    vi.mocked(api.classifyGeneration).mockResolvedValue('site_change')
    await say(wrapper, 'Make the website blue')
    await vi.waitFor(() => expect(api.sendSiteChat).toHaveBeenCalled(), FOLLOW)

    expect(vi.mocked(api.sendSiteChat).mock.calls[0][3]).toBe(view.index)
  })

  it('asks nothing about programs before a website turn in a project with skills', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.setExecutionConsent).mockClear()
    const wrapper = await factory()
    await flushPromises()

    // No leave to run programs was given, and none is asked for: a site is
    // written, not run.
    await buildSite(wrapper, builtSite())
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
    expect(api.sendAgentChat).not.toHaveBeenCalled()

    // Nor for a change of that site.
    vi.mocked(api.sendSiteChat).mockClear()
    await say(wrapper, 'Make the headline larger')
    await vi.waitFor(() => expect(api.sendSiteChat).toHaveBeenCalled(), FOLLOW)
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
    expect(api.setExecutionConsent).not.toHaveBeenCalled()
    h.agentDoneCb?.()
    await flushPromises()

    // Other work in that project still asks first, and sends nothing before the answer.
    vi.mocked(api.sendSiteChat).mockClear()
    await say(wrapper, 'Summarise report.pdf')
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(true)
    expect(api.sendSiteChat).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()
  })

  it('does not send a message into a chat it was not written in', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    const wrapper = await factory()
    await flushPromises()
    // The app is still reading what the message asks.
    let read: (kind: 'site') => void = () => undefined
    vi.mocked(api.classifyGeneration).mockReturnValueOnce(
      new Promise((resolve) => {
        read = resolve
      }),
    )
    await say(wrapper, 'Create a website for my bakery')
    await flushPromises()

    // Meanwhile the person starts a new chat.
    await wrapper.get('[data-testid="chat-new-thread"]').trigger('click')
    await flushPromises()
    read('site')
    await flushPromises()

    expect(api.sendSiteChat).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
    expect(wrapper.findAll('.msg.user')).toHaveLength(0)
  })

  it('does not show or open the site of a turn the person has left', async () => {
    const wrapper = await factory()
    await flushPromises()
    vi.mocked(api.classifyGeneration).mockResolvedValue('site')
    await say(wrapper, 'Create a website for my bakery')
    await vi.waitFor(() => expect(api.sendSiteChat).toHaveBeenCalled(), FOLLOW)

    // The turn ends, and only then its site arrives.
    h.agentDoneCb?.()
    await flushPromises()
    h.siteCb?.(builtSite())
    await flushPromises()

    expect(api.openSite).not.toHaveBeenCalled()
    expect(wrapper.find('[data-testid^="site-card-"]').exists()).toBe(false)
  })

  it('sends inside the active project and never picks a model itself', async () => {
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.get('[data-testid="chat-model-chip"]').text()).toContain('gpt-4o-mini')
    expect(wrapper.get('[data-testid="chat-model-chip"]').text()).not.toContain('openai:')

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    expect(api.sendChat).toHaveBeenCalledWith('p1', [{ role: 'user', content: 'Ping' }], null)
  })

  it('falls back to a plain chat turn when the classifier fails', async () => {
    vi.mocked(api.classifyGeneration).mockRejectedValue({
      code: 'classify_missing',
      message: 'classify_generation not found',
    })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('ein echtes bild einer katze')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    // The message is never lost: no generation, but the chat still answers.
    expect(api.generateAndAttach).not.toHaveBeenCalled()
    expect(api.sendChat).toHaveBeenCalledWith(
      'p1',
      [{ role: 'user', content: 'ein echtes bild einer katze' }],
      null,
    )
    expect(wrapper.find('.banner-error').exists()).toBe(false)
  })

  it('keeps a plain chat reply as a document, but not when the assistant asks back', async () => {
    vi.mocked(api.classifyGeneration).mockResolvedValue('document')
    vi.mocked(api.saveTextArtifact).mockResolvedValue({
      path: '/tmp/out/mats.md',
      name: 'mats.md',
      kind: 'document',
      fileId: 21,
    })
    const wrapper = await factory()
    await flushPromises()

    // A clarifying question is not the document.
    await wrapper.find('textarea').setValue('Write a document about Mats')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.tokenCb?.('Happy to. Which Mats do you mean — the colleague or the cat?')
    h.doneCb?.()
    await flushPromises()
    expect(api.saveTextArtifact).not.toHaveBeenCalled()

    // Real content is.
    await wrapper.find('textarea').setValue('The cat. Write the document now.')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.tokenCb?.('# Mats\n\nMats is a grey cat who sleeps on the printer.')
    h.doneCb?.()
    await flushPromises()
    expect(api.saveTextArtifact).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.saveTextArtifact).mock.calls[0][1]).toContain('# Mats')
    expect(wrapper.text()).toContain('mats.md')
  })

  it('never keeps a skill turn as a text document — the skills write the real file', async () => {
    vi.mocked(api.classifyGeneration).mockResolvedValue('document')
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.getExecutionConsent).mockResolvedValue(true)
    const wrapper = await factory()
    await flushPromises()

    await wrapper
      .find('textarea')
      .setValue('Write a Word document (.docx) for me. Ask me for the topic first.')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    expect(api.sendAgentChat).toHaveBeenCalled()
    expect(api.generateAndAttach).not.toHaveBeenCalled()

    h.agentTextCb?.('Sure. What should the document be about, and how long should it be?')
    h.agentDoneCb?.()
    await flushPromises()
    expect(api.saveTextArtifact).not.toHaveBeenCalled()
    expect(wrapper.text()).not.toContain('Saved this document')
  })

  it('creates an image in the project instead of chatting when asked for a picture', async () => {
    vi.mocked(api.classifyGeneration).mockResolvedValue('image')
    vi.mocked(api.generateAndAttach).mockResolvedValue({
      path: '/tmp/out/cat.png',
      name: 'cat.png',
      kind: 'image',
      fileId: 12,
    })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('ein echtes bild einer katze')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    expect(api.generateAndAttach).toHaveBeenCalledWith('p1', 'image', 'ein echtes bild einer katze')
    expect(api.sendChat).not.toHaveBeenCalled()
    expect(wrapper.find('.artifact-image').exists()).toBe(true)
    expect(wrapper.text()).toContain('Saved this image in the project.')
  })

  it('shows the bound Assistant and pins the thread pick on the wire', async () => {
    vi.mocked(api.listAssistants).mockResolvedValue([
      {
        id: 7,
        name: 'Writer',
        description: null,
        icon: null,
        status: 'published',
        models: null,
      },
      {
        id: 9,
        name: 'Reviewer',
        description: null,
        icon: null,
        status: 'published',
        models: null,
      },
    ])
    const bound = { ...withModel, assistantIds: [7, 9], defaultAssistantId: 7 }
    const wrapper = await factory(bound, [bound])
    await flushPromises()

    const select = wrapper.get('[data-testid="chat-assistant-select"]')
    expect(select.text()).toContain('Project default (Writer)')
    expect(select.text()).toContain('Reviewer')

    await select.setValue('9')
    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()

    // The pin travels as an id for the Rust side; the model is still the project's.
    expect(api.sendChat).toHaveBeenCalledWith('p1', [{ role: 'user', content: 'Ping' }], 9)
    expect(vi.mocked(api.saveChat).mock.calls[0][0].assistantId).toBe(9)
    expect(wrapper.get('[data-testid="chat-model-chip"]').text()).toContain('gpt-4o-mini')
  })

  it('only counts skills the project enabled as active', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('slides'), skill('csv-insights')])
    const narrowed = { ...withModel, enabledSkills: ['slides'] }
    const wrapper = await factory(narrowed, [narrowed])
    await flushPromises()
    expect(wrapper.get('.skills-pill').text()).toContain('1 skill')

    const none = { ...withModel, enabledSkills: [] }
    const bare = await factory(none, [none])
    await flushPromises()
    expect(bare.find('.skills-pill').exists()).toBe(false)
    await bare.find('textarea').setValue('Ping')
    await bare.find('button.btn-primary').trigger('click')
    await flushPromises()
    // Without an overlay the turn is a plain chat, never an agent turn.
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect(api.sendChat).toHaveBeenCalled()
  })

  it('shows a single bound Assistant as a chip that leads to Agents', async () => {
    vi.mocked(api.listAssistants).mockResolvedValue([
      { id: 7, name: 'Writer', description: null, icon: null, status: null, models: null },
    ])
    const bound = { ...withModel, assistantIds: [7], defaultAssistantId: 7 }
    const wrapper = await factory(bound, [bound])
    await flushPromises()

    expect(wrapper.find('[data-testid="chat-assistant-select"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="chat-assistant-chip"]').text()).toContain('Writer')
  })

  it('blocks sending when the project has no Chat model', async () => {
    const wrapper = await factory(withoutModel)
    await flushPromises()

    expect(wrapper.find('[data-testid="chat-no-model"]').exists()).toBe(true)
    expect((wrapper.get('textarea').element as HTMLTextAreaElement).disabled).toBe(true)
    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    expect(api.sendChat).not.toHaveBeenCalled()
  })

  it('offers help with the choice where a Chat model is missing', async () => {
    const wrapper = await factory(withoutModel)
    await flushPromises()
    const ui = useUiStore(pinia)
    expect(ui.view).toBe('chat')

    await wrapper.get('[data-testid="chat-ask-parrot"]').trigger('click')

    expect(ui.view).toBe('models')
    // The Models screen reads the wish once and opens the help with it.
    expect(ui.takeParrotWish()).toBe(true)
    expect(ui.takeParrotWish()).toBe(false)
  })

  it('persists the thread on send and again when the answer completes', async () => {
    vi.mocked(api.listChats).mockResolvedValue([
      {
        id: 'c-new',
        projectId: 'p1',
        title: 'Ping',
        createdAt: '2026-09-10T00:00:00Z',
        updatedAt: '2026-09-10T00:00:01Z',
        messageCount: 2,
        assistantId: null,
      },
    ])
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    expect(api.newChat).toHaveBeenCalledWith('p1')
    expect(api.saveChat).toHaveBeenCalledTimes(1)

    h.tokenCb?.('PONG')
    h.doneCb?.()
    await flushPromises()

    expect(api.saveChat).toHaveBeenCalledTimes(2)
    const saved = vi.mocked(api.saveChat).mock.calls[1][0]
    expect(saved.projectId).toBe('p1')
    expect(saved.messages.map((m) => m.role)).toEqual(['user', 'assistant'])
    expect(saved.messages[1].model).toBe('openai:gpt-4o-mini:chat')
    expect(saved.messages[0].model).toBe('')
    expect(JSON.stringify(saved)).not.toContain('sk_')
    expect(wrapper.get('[data-testid="chat-threads"]').text()).toContain('Ping')
  })

  it('says that an answer was cut off, and continues it with one click', async () => {
    const wrapper = await factory()
    await flushPromises()
    await wrapper.find('textarea').setValue('Write a long essay')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.tokenCb?.('Once upon a time')
    h.truncatedCb?.()
    h.doneCb?.()
    await flushPromises()

    // The row says it; the answer itself holds only what the model wrote.
    expect(wrapper.get('[data-testid="chat-next-cut"]').text()).toBe('The answer was cut off.')
    expect(wrapper.get('[data-testid="message-text"]').text()).toBe('Once upon a time')
    // The answer is not whole: nothing offers to shorten it.
    expect(wrapper.find('[data-testid="chat-next-shorter"]').exists()).toBe(false)
    // It is kept with the chat, so the offer is still there when the chat is opened again.
    const saved = vi.mocked(api.saveChat).mock.calls.at(-1)?.[0]
    expect(saved?.messages.at(-1)).toMatchObject({ content: 'Once upon a time', outcome: 'cut' })

    await wrapper.find('textarea').setValue('half a thought')
    await wrapper.get('[data-testid="chat-next-continue"]').trigger('click')
    await flushPromises()

    expect(api.sendChat).toHaveBeenCalledTimes(2)
    expect(vi.mocked(api.sendChat).mock.calls.at(-1)?.[1]).toEqual([
      { role: 'user', content: 'Write a long essay' },
      { role: 'assistant', content: 'Once upon a time' },
      { role: 'user', content: messages.en.chat.next.continueText },
    ])
    expect(composerText(wrapper)).toBe('half a thought')

    // The rest arrives whole: the offer is gone, and the usual steps are back.
    h.tokenCb?.(', there was an oak.')
    h.doneCb?.()
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-next-cut"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="chat-next-shorter"]').exists()).toBe(true)
  })

  it('takes a late report of a cut-off answer for nothing once the turn is over', async () => {
    const wrapper = await factory()
    await flushPromises()
    await wrapper.find('textarea').setValue('Write a long essay')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    h.tokenCb?.('Once upon a time.')
    h.doneCb?.()
    await flushPromises()

    h.truncatedCb?.()
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-next-cut"]').exists()).toBe(false)
  })

  it('folds the history to a date rail whose stamps unfold a preview card to the right', async () => {
    vi.useFakeTimers()
    try {
      vi.mocked(api.listChats).mockResolvedValue([
        {
          id: 'c1',
          projectId: 'p1',
          title: 'Volcano essay',
          createdAt: '2026-09-10T00:00:00Z',
          updatedAt: '2026-09-10T09:30:00Z',
          messageCount: 2,
          assistantId: null,
        },
      ])
      vi.mocked(api.loadChat)
        .mockReset()
        .mockResolvedValue({
          id: 'c1',
          projectId: 'p1',
          title: 'Volcano essay',
          createdAt: '2026-09-10T00:00:00Z',
          updatedAt: '2026-09-10T09:30:00Z',
          assistantId: null,
          messages: [
            { role: 'user', content: 'How do volcanoes form?', model: '', createdAt: '' },
            {
              role: 'assistant',
              content: 'Magma rises through the crust…',
              model: 'x',
              createdAt: '',
            },
          ],
        })
      const wrapper = await factory()
      await flushPromises()

      // Unfolded: titles are visible.
      const rail = wrapper.get('[data-testid="chat-threads"]')
      expect(rail.text()).toContain('Volcano essay')

      // The chats pill folds it to a rail: "+" and one stamp per chat, no title.
      await wrapper.get('[data-testid="pill-chats"]').trigger('click')
      await flushPromises()
      expect(api.setUiPrefs).toHaveBeenCalledWith(
        expect.objectContaining({ historyCollapsed: true }),
      )
      expect(rail.classes()).toContain('collapsed')
      expect(rail.get('[data-testid="chat-new-thread"]').text()).toBe('+')
      const stamp = rail.get('[data-testid="chat-thread-c1"]')
      expect(stamp.text()).not.toContain('Volcano essay')
      expect(stamp.attributes('title')).toBe('Volcano essay')

      // Hover: the card shows the title and the first lines, without opening the chat.
      await stamp.trigger('mouseenter')
      vi.advanceTimersByTime(300)
      await flushPromises()
      const peek = document.body.querySelector('[data-testid="chat-peek"]')
      expect(peek?.textContent).toContain('Volcano essay')
      expect(peek?.textContent).toContain('Magma rises through the crust')
      expect(api.loadChat).toHaveBeenCalledWith('p1', 'c1')
      expect(wrapper.find('[data-testid="chat-welcome"]').exists()).toBe(true)

      await stamp.trigger('mouseleave')
      vi.advanceTimersByTime(300)
      await flushPromises()
      expect(document.body.querySelector('[data-testid="chat-peek"]')).toBeNull()

      // The rail's own button unfolds it again.
      await rail.get('[data-testid="chat-history-toggle"]').trigger('click')
      await flushPromises()
      expect(rail.classes()).not.toContain('collapsed')
      expect(rail.text()).toContain('Volcano essay')
    } finally {
      vi.useRealTimers()
    }
  })

  it('opens a saved thread and reloads the list on project switch', async () => {
    vi.mocked(api.listChats).mockResolvedValueOnce([
      {
        id: 'c1',
        projectId: 'p1',
        title: 'Old',
        createdAt: '2026-09-10T00:00:00Z',
        updatedAt: '2026-09-10T00:00:00Z',
        messageCount: 2,
        assistantId: null,
      },
    ])
    vi.mocked(api.loadChat).mockResolvedValue({
      id: 'c1',
      projectId: 'p1',
      title: 'Old',
      createdAt: '2026-09-10T00:00:00Z',
      updatedAt: '2026-09-10T00:00:00Z',
      assistantId: null,
      messages: [
        { role: 'user', content: 'Earlier question', model: '', createdAt: '' },
        {
          role: 'assistant',
          content: 'Earlier answer',
          model: 'x',
          createdAt: '',
          steps: [
            { kind: 'read_file', detail: 'plan.md', status: 'ok', ms: 40 },
            { kind: 'knowledge_search', detail: 'clause', status: 'stopped', ms: 1200 },
          ],
          elapsedMs: 2100,
          outcome: 'stopped',
        },
      ],
    })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-testid="chat-thread-c1"]').trigger('click')
    await flushPromises()
    expect(api.loadChat).toHaveBeenCalledWith('p1', 'c1')
    expect(wrapper.text()).toContain('Earlier answer')
    // The answer comes back with what its turn did and how it ended; nothing runs.
    const receipt = wrapper.get('[data-testid="turn-receipt"]')
    expect(receipt.text()).toContain('2 s · Read a file · Stopped')
    expect(wrapper.find('.spinner').exists()).toBe(false)

    vi.mocked(api.listChats).mockResolvedValueOnce([])
    vi.mocked(api.setActiveProject).mockResolvedValue({
      projects: [withModel, withoutModel],
      activeId: 'p2',
      personalId: 'p1',
    })
    await switchProject(wrapper, 'p2')
    await vi.waitFor(() => {
      expect(api.listChats).toHaveBeenLastCalledWith('p2')
      expect(wrapper.text()).not.toContain('Earlier answer')
    }, FOLLOW)
  })

  it('shows the disconnected copy on an unauthorized stream error', async () => {
    const wrapper = await factory()
    await flushPromises()

    h.errorCb?.({ code: 'unauthorized', message: 'gone' })
    await flushPromises()

    expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.unauthorized)
  })

  it('shows the five default example tiles for ready skills', async () => {
    vi.mocked(api.listSkills).mockResolvedValueOnce([
      skill('email-draft'),
      skill('calendar-event'),
      skill('vcard'),
      skill('docx'),
      skill('xlsx'),
      skill('slides'),
      skill('pptx', { blocked: true }),
    ])
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.get('[data-testid="task-studio"]').text()).toContain('What can I do here')
    expect(wrapper.text()).toContain('Follow up in Outlook')
    expect(wrapper.text()).toContain('Put it on the calendar')
    expect(wrapper.text()).toContain('Save a contact')
    // The two Office examples are part of the start screen now.
    expect(wrapper.text()).toContain('Write a Word document')
    expect(wrapper.text()).toContain('Build an Excel workbook')
    expect(wrapper.text()).not.toContain('Pitch it in five slides')
    expect(wrapper.text()).not.toContain('Make a PowerPoint deck')
    expect(wrapper.findAll('.studio-card')).toHaveLength(5)
  })

  it('fills the composer from a card without sending', async () => {
    vi.mocked(api.listSkills).mockResolvedValueOnce([skill('email-draft')])
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-task="followupEmail"]').trigger('click')

    const textarea = wrapper.get('textarea').element as HTMLTextAreaElement
    expect(textarea.value).toContain('.eml')
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect(api.sendChat).not.toHaveBeenCalled()
  })

  it('shows the user-saved example tiles', async () => {
    vi.mocked(api.getStudioTiles).mockResolvedValueOnce(['slides', 'invoice', 'chart'])
    vi.mocked(api.listSkills).mockResolvedValueOnce([
      skill('slides'),
      skill('invoice'),
      skill('chart'),
    ])
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.text()).toContain('Pitch it in five slides')
    expect(wrapper.text()).toContain('Send a clean invoice')
    expect(wrapper.text()).toContain('Chart these numbers')
    expect(wrapper.text()).not.toContain('Follow up in Outlook')
    expect(wrapper.findAll('.studio-card')).toHaveLength(3)
  })

  it('lets the user change which example tiles are shown', async () => {
    vi.mocked(api.listSkills).mockResolvedValueOnce([
      skill('email-draft'),
      skill('calendar-event'),
      skill('vcard'),
      skill('docx'),
      skill('xlsx'),
      skill('slides'),
    ])
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-testid="btn-choose-tiles"]').trigger('click')
    const slides = wrapper.get('[data-skill="slides"] input')
    // Five tiles are already picked, so a sixth cannot be added.
    expect((slides.element as HTMLInputElement).disabled).toBe(true)

    await wrapper.get('[data-skill="vcard"] input').setValue(false)
    await flushPromises()
    expect((slides.element as HTMLInputElement).disabled).toBe(false)

    await slides.setValue(true)
    await wrapper.get('[data-testid="btn-save-tiles"]').trigger('click')
    await flushPromises()

    expect(api.setStudioTiles).toHaveBeenCalledWith([
      'email-draft',
      'calendar-event',
      'docx',
      'xlsx',
      'slides',
    ])
    expect(wrapper.text()).toContain('Pitch it in five slides')
    expect(wrapper.text()).not.toContain('Save a contact')
  })
  it('dictates into the composer only — nothing is sent until the user does', async () => {
    const withVoice = { ...withModel, models: { ...withModel.models, voice: 'whisper-1' } }
    const wrapper = await factory(withVoice, [withVoice, withoutModel])
    await flushPromises()
    const textarea = wrapper.find('textarea')
    await textarea.setValue('Draft:')
    const mic = wrapper.getComponent({ name: 'DictationButton' })

    mic.vm.$emit('start')
    mic.vm.$emit('interim', 'call the')
    await flushPromises()
    expect((textarea.element as HTMLTextAreaElement).value).toBe('Draft: call the')
    expect((wrapper.find('button.btn-primary').element as HTMLButtonElement).disabled).toBe(true)

    mic.vm.$emit('done', 'Call the landlord tomorrow.')
    await flushPromises()
    expect((textarea.element as HTMLTextAreaElement).value).toBe(
      'Draft: Call the landlord tomorrow.',
    )
    expect((wrapper.find('button.btn-primary').element as HTMLButtonElement).disabled).toBe(false)
    expect(api.sendChat).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()
  })

  it('keeps a composer draft when switching projects', async () => {
    const wrapper = await factory()
    await flushPromises()
    await wrapper.find('textarea').setValue('typed in work')
    vi.mocked(api.setActiveProject).mockResolvedValue({
      projects: [withModel, withoutModel],
      activeId: 'p2',
      personalId: 'p1',
    })
    await switchProject(wrapper, 'p2')
    expect(composerText(wrapper)).toBe('')

    vi.mocked(api.setActiveProject).mockResolvedValue({
      projects: [withModel, withoutModel],
      activeId: 'p1',
      personalId: 'p1',
    })
    await switchProject(wrapper, 'p1', 'typed in work')
    expect(composerText(wrapper)).toBe('typed in work')
  })

  it('has no mic until the project has a Dictation model', async () => {
    const wrapper = await factory()
    await flushPromises()
    expect(wrapper.find('[data-testid="dictation-toggle"]').exists()).toBe(false)
  })

  it('turns web search on for the project from the composer', async () => {
    vi.mocked(api.updateProject).mockImplementation(async (id, patch) => ({
      ...withModel,
      id,
      webSearch: patch.webSearch === true,
    }))
    const wrapper = await factory()
    await flushPromises()

    const toggle = wrapper.get('[data-testid="composer-web-search"]')
    expect(toggle.attributes('aria-pressed')).toBe('false')
    expect(toggle.attributes('title')).toContain('Web search is off')

    await toggle.trigger('click')
    await flushPromises()
    expect(api.updateProject).toHaveBeenCalledWith('p1', { webSearch: true })
    expect(useProjectsStore(pinia).active?.webSearch).toBe(true)
    expect(wrapper.get('[data-testid="composer-web-search"]').attributes('aria-pressed')).toBe(
      'true',
    )
    // The composer says what it means: the question goes to a search provider.
    expect(wrapper.get('[data-testid="composer-web-search"]').attributes('title')).toContain(
      'sources',
    )
  })

  /** A workspace list that holds the project's Chat model with the given facts. */
  function chatCatalog(facts: Partial<CatalogEntry>): ModelCatalog {
    const chat: CatalogEntry = {
      id: 'openai:gpt-4o-mini:chat',
      providerId: 'gpt-4o-mini',
      service: 'openai',
      name: 'GPT-4o mini',
      available: true,
      unavailableReason: null,
      ...facts,
    }
    return {
      slots: {
        chat: [chat],
        voice: [],
        speak: [],
        vision: [],
        image: [],
        video: [],
        embed: [],
        docs: [],
      },
      sources: {
        chat: 'catalog',
        voice: 'none',
        speak: 'none',
        vision: 'none',
        image: 'none',
        video: 'none',
        embed: 'none',
        docs: 'none',
      },
      catalogMissing: false,
    }
  }

  it('offers the thinking levels of the Chat model in the composer and saves a change', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: chatCatalog({ country: 'DE', effortLevels: ['low', 'medium', 'high'] }),
      rebound: false,
    })
    vi.mocked(api.updateProject).mockImplementation(async (id, patch) => ({
      ...withModel,
      id,
      thinkingEffort: patch.thinkingEffort || null,
    }))
    const wrapper = await factory()
    await flushPromises()

    const select = wrapper.get('[data-testid="thinking-level-select"]')
    expect(select.findAll('option').map((option) => option.text())).toEqual([
      'Model decides',
      'Low',
      'Medium',
      'High',
    ])
    expect((select.element as HTMLSelectElement).value).toBe('')

    await select.setValue('high')
    await flushPromises()
    expect(api.updateProject).toHaveBeenCalledWith('p1', { thinkingEffort: 'high' })
    expect(useProjectsStore(pinia).active?.thinkingEffort).toBe('high')
    expect(
      (wrapper.get('[data-testid="thinking-level-select"]').element as HTMLSelectElement).value,
    ).toBe('high')

    // Handing the choice back sends an empty level.
    await wrapper.get('[data-testid="thinking-level-select"]').setValue('')
    await flushPromises()
    expect(api.updateProject).toHaveBeenLastCalledWith('p1', { thinkingEffort: '' })
    expect(useProjectsStore(pinia).active?.thinkingEffort).toBeNull()
  })

  it('says next to the model where it runs', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: chatCatalog({ country: 'DE' }),
      rebound: false,
    })
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.get('[data-testid="chat-model-place"]').text()).toBe('· Germany')
    // This model takes no level, so the composer offers none.
    expect(wrapper.find('[data-testid="thinking-level"]').exists()).toBe(false)
  })

  it('asks for the model list again on the way back when it could not be read', async () => {
    // The workspace is out of reach when the chat opens.
    vi.mocked(api.getModelCatalog).mockRejectedValue({ code: 'network', message: 'offline' })
    pinia = createPinia()
    setActivePinia(pinia)
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    vi.mocked(api.listProjects).mockResolvedValue({
      projects: [withModel],
      activeId: withModel.id,
      personalId: withModel.id,
    })
    await useProjectsStore(pinia).load()
    // The app keeps its screens alive and shows one at a time.
    const onChat = ref(true)
    const Screens = defineComponent({
      setup: () => () =>
        h2(KeepAlive, null, { default: () => (onChat.value ? h2(ChatView) : h2('p')) }),
    })
    const wrapper = mount(Screens, {
      global: { plugins: [pinia, i18n], stubs: { DictationButton: DictationStub } },
    })
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-model-place"]').exists()).toBe(false)
    const asked = vi.mocked(api.getModelCatalog).mock.calls.length

    // The person looks at another screen, the workspace is back, they return.
    onChat.value = false
    await flushPromises()
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: chatCatalog({ country: 'DE', effortLevels: ['low', 'high'] }),
      rebound: false,
    })
    onChat.value = true
    await flushPromises()

    expect(vi.mocked(api.getModelCatalog).mock.calls.length).toBe(asked + 1)
    expect(wrapper.get('[data-testid="chat-model-place"]').text()).toBe('· Germany')
    expect(wrapper.find('[data-testid="thinking-level-select"]').exists()).toBe(true)

    // A list that was read is not asked for again on every return.
    onChat.value = false
    await flushPromises()
    onChat.value = true
    await flushPromises()
    expect(vi.mocked(api.getModelCatalog).mock.calls.length).toBe(asked + 1)
  })

  it('names own machines as the place of a model the workspace runs itself', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: chatCatalog({ local: true, country: 'DE' }),
      rebound: false,
    })
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.get('[data-testid="chat-model-place"]').text()).toBe('· own machines')
  })

  it('shows neither a place nor a level while the workspace says nothing about the model', async () => {
    const wrapper = await factory()
    await flushPromises()

    expect(wrapper.find('[data-testid="chat-model-place"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="thinking-level"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="chat-model-chip"]').text()).toContain('gpt-4o-mini')
  })

  it('says so when the thinking level cannot be saved', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: chatCatalog({ effortLevels: ['low', 'high'] }),
      rebound: false,
    })
    vi.mocked(api.updateProject).mockRejectedValue({ code: 'unexpected', message: 'disk full' })
    const wrapper = await factory()
    await flushPromises()

    await wrapper.get('[data-testid="thinking-level-select"]').setValue('high')
    await flushPromises()

    // The error line of the chat says it; the level stays as it was.
    expect(wrapper.text()).toContain('Unexpected error.')
    expect(useProjectsStore(pinia).active?.thinkingEffort ?? null).toBeNull()
    expect(
      (wrapper.get('[data-testid="thinking-level-select"]').element as HTMLSelectElement).value,
    ).toBe('')
  })

  it('sends a queued Agents starter as a skill turn', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('hello-files')])
    vi.mocked(api.getExecutionConsent).mockResolvedValue(true)
    const wrapper = await factory()
    await flushPromises()

    useUiStore(pinia).queueChatPrompt(
      'Use the hello-files skill. Read its instructions, write hello.txt into the out-box.',
      true,
    )
    // The queued prompt is picked up, the skills and the consent are read,
    // and only then the turn is sent: wait for the send, not for one flush.
    await vi.waitFor(() => expect(api.sendAgentChat).toHaveBeenCalled(), FOLLOW)

    const sent = vi.mocked(api.sendAgentChat).mock.calls[0]
    expect(sent[0]).toBe('p1')
    expect(sent[1][0].content).toContain('hello-files')
    expect(wrapper.find('textarea').exists()).toBe(true)
  })

  it('asks before a skill runs programs and remembers an allow', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.setExecutionConsent).mockClear()
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Make a Word file')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(true)
    expect(api.sendAgentChat).not.toHaveBeenCalled()

    await wrapper.get('[data-testid="chat-consent-allow"]').trigger('click')
    await flushPromises()
    expect(api.setExecutionConsent).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.sendAgentChat).mock.calls[0][2]).toBe(true)
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
  })

  it('runs a skill turn without programs when the user says not now', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.setExecutionConsent).mockClear()
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Make a Word file')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    await wrapper.get('[data-testid="chat-consent-not-now"]').trigger('click')
    await flushPromises()

    expect(api.setExecutionConsent).not.toHaveBeenCalled()
    expect(vi.mocked(api.sendAgentChat).mock.calls[0][2]).toBe(false)
  })

  it('closes the consent dialog on Escape without sending and keeps the text', async () => {
    vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
    vi.mocked(api.setExecutionConsent).mockClear()
    const wrapper = await factory()
    await flushPromises()

    await wrapper.find('textarea').setValue('Make a Word file')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    await wrapper.get('[data-testid="chat-consent"]').trigger('keydown', { key: 'Escape' })
    await flushPromises()

    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
    expect(api.setExecutionConsent).not.toHaveBeenCalled()
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect((wrapper.find('textarea').element as HTMLTextAreaElement).value).toBe('Make a Word file')
  })

  it('does not send on Enter while a dictation take is running', async () => {
    const withVoice = { ...withModel, models: { ...withModel.models, voice: 'whisper-1' } }
    const wrapper = await factory(withVoice, [withVoice, withoutModel])
    await flushPromises()
    const textarea = wrapper.find('textarea')
    await textarea.setValue('Draft:')
    const mic = wrapper.getComponent({ name: 'DictationButton' })

    mic.vm.$emit('start')
    await flushPromises()
    await textarea.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(api.sendChat).not.toHaveBeenCalled()

    mic.vm.$emit('done', 'call the landlord')
    await flushPromises()
    await textarea.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(api.sendChat).toHaveBeenCalledWith(
      'p1',
      [{ role: 'user', content: 'Draft: call the landlord' }],
      null,
    )
  })

  it('drops a queued Agents starter when the project changes', async () => {
    const other = project('p3', 'Home', 'openai:gpt-4o-mini:chat')
    const plain = { ...withModel, enabledSkills: [] }
    const wrapper = await factory(plain, [plain, other])
    await flushPromises()

    useUiStore(pinia).queueChatPrompt('Use the hello-files skill.', false)
    await flushPromises()
    vi.mocked(api.setActiveProject).mockResolvedValue({
      projects: [plain, other],
      activeId: 'p3',
      personalId: 'p1',
    })
    await switchProject(wrapper, 'p3')

    await wrapper.find('textarea').setValue('Ping')
    await wrapper.find('button.btn-primary').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="chat-consent"]').exists()).toBe(false)
    expect(api.sendAgentChat).not.toHaveBeenCalled()
    expect(api.sendChat).toHaveBeenCalledWith('p3', [{ role: 'user', content: 'Ping' }], null)
  })

  describe('ideas to start with', () => {
    const study = { ...withModel, enabledSkills: [], purpose: 'study' }
    const idea = messages.en.chat.starters.study['1'].text

    it('puts an idea into the composer with its first gap selected, and sends nothing', async () => {
      const wrapper = await factory(study, [study])
      await flushPromises()

      await wrapper.get('[data-testid="starter-1"]').trigger('click')
      await flushPromises()

      const field = wrapper.find('textarea').element as HTMLTextAreaElement
      expect(field.value).toBe(idea)
      // The next key replaces the gap.
      expect(idea.slice(field.selectionStart, field.selectionEnd)).toBe('[topic]')
      expect(api.sendChat).not.toHaveBeenCalled()
    })

    it('keeps what the person had typed, under the idea', async () => {
      const wrapper = await factory(study, [study])
      await flushPromises()
      await wrapper.find('textarea').setValue('half a thought')

      await wrapper.get('[data-testid="starter-1"]').trigger('click')
      await flushPromises()

      expect(composerText(wrapper)).toBe(`${idea}\n\nhalf a thought`)
    })

    it('asks what the project is for, keeps the answer and then offers its ideas', async () => {
      const plain = { ...withModel, enabledSkills: [] }
      vi.mocked(api.updateProject).mockReset()
      vi.mocked(api.updateProject).mockImplementation(async (id, patch) => ({
        ...plain,
        id,
        purpose: patch.purpose || null,
      }))
      const wrapper = await factory(plain, [plain])
      await flushPromises()
      expect(wrapper.find('[data-testid="starter-1"]').exists()).toBe(false)

      await wrapper.get('[data-testid="starters-pick-legal"]').trigger('click')
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledWith('p1', { purpose: 'legal' })
      expect(wrapper.get('[data-testid="starters-purpose"]').text()).toContain(
        messages.en.projects.purposes.legal,
      )
      expect(wrapper.get('[data-testid="starter-1"]').text()).toContain(
        messages.en.chat.starters.legal['1'].title,
      )
    })

    it('says so when the answer cannot be kept', async () => {
      const plain = { ...withModel, enabledSkills: [] }
      vi.mocked(api.updateProject).mockReset()
      vi.mocked(api.updateProject).mockRejectedValue({ code: 'unexpected', message: 'disk full' })
      const wrapper = await factory(plain, [plain])
      await flushPromises()

      await wrapper.get('[data-testid="starters-pick-data"]').trigger('click')
      await flushPromises()

      expect(wrapper.text()).toContain(messages.en.errors.unexpected)
      expect(wrapper.find('[data-testid="starter-1"]').exists()).toBe(false)
    })
  })

  describe('the row under the last answer', () => {
    const plain = { ...withModel, enabledSkills: [] }

    /** Ask `text` and let the model answer `answer`. */
    async function exchange(
      wrapper: Awaited<ReturnType<typeof factory>>,
      text: string,
      answer: string,
    ): Promise<void> {
      await wrapper.find('textarea').setValue(text)
      await wrapper.find('button.btn-primary').trigger('click')
      await flushPromises()
      await answerWith(answer)
    }

    async function answerWith(answer: string): Promise<void> {
      h.tokenCb?.(answer)
      h.doneCb?.()
      await flushPromises()
    }

    const lastWire = () => vi.mocked(api.sendChat).mock.calls.at(-1)?.[1]

    it('asks the same question again in place of the answer it had', async () => {
      const wrapper = await factory(plain, [plain])
      await flushPromises()
      await exchange(wrapper, 'What is oak?', 'A soft wood.')
      expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(true)

      await wrapper.get('[data-testid="chat-next-again"]').trigger('click')
      await flushPromises()

      // The question goes out alone: the answer it had is not part of the chat any more.
      expect(api.sendChat).toHaveBeenCalledTimes(2)
      expect(lastWire()).toEqual([{ role: 'user', content: 'What is oak?' }])
      expect(wrapper.text()).not.toContain('A soft wood.')
      // No row while the new answer is written.
      expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(false)

      await answerWith('A hard wood.')
      expect(wrapper.findAll('.msg.user')).toHaveLength(1)
      expect(wrapper.text()).toContain('A hard wood.')
    })

    it('sends a request as the next message and gives the draft back', async () => {
      const wrapper = await factory(plain, [plain])
      await flushPromises()
      await exchange(wrapper, 'What is oak?', 'A hard wood.')
      await wrapper.find('textarea').setValue('half a thought')

      await wrapper.get('[data-testid="chat-next-table"]').trigger('click')
      await flushPromises()

      expect(lastWire()).toEqual([
        { role: 'user', content: 'What is oak?' },
        { role: 'assistant', content: 'A hard wood.' },
        { role: 'user', content: 'Show that as a table.' },
      ])
      expect(composerText(wrapper)).toBe('half a thought')
    })

    it('keeps the answer and what is typed while the person is asked about programs', async () => {
      vi.mocked(api.listSkills).mockResolvedValue([skill('docx')])
      vi.mocked(api.sendAgentChat).mockClear()
      const wrapper = await factory()
      await flushPromises()
      const consent = '[data-testid="chat-consent"]'
      const notNow = '[data-testid="chat-consent-not-now"]'
      // A project with skills asks once; "not now" is no lasting answer.
      await wrapper.find('textarea').setValue('What is oak?')
      await wrapper.findAll('button.btn-primary').at(-1)?.trigger('click')
      await flushPromises()
      await wrapper.get(notNow).trigger('click')
      await flushPromises()
      h.agentTextCb?.('A soft wood.')
      h.agentDoneCb?.()
      await flushPromises()
      expect(api.sendAgentChat).toHaveBeenCalledTimes(1)
      await wrapper.find('textarea').setValue('half a thought')

      // Asked again: the question about programs comes first, and nothing has moved.
      await wrapper.get('[data-testid="chat-next-again"]').trigger('click')
      await flushPromises()
      expect(wrapper.find(consent).exists()).toBe(true)
      expect(wrapper.text()).toContain('A soft wood.')
      expect(composerText(wrapper)).toBe('half a thought')

      // Escape sends nothing: the answer and the half-written message stay.
      await wrapper.get(consent).trigger('keydown', { key: 'Escape' })
      await flushPromises()
      expect(wrapper.find(consent).exists()).toBe(false)
      expect(api.sendAgentChat).toHaveBeenCalledTimes(1)
      expect(wrapper.text()).toContain('A soft wood.')
      expect(composerText(wrapper)).toBe('half a thought')

      // With an answer the question goes out again, in place of the old exchange.
      await wrapper.get('[data-testid="chat-next-again"]').trigger('click')
      await flushPromises()
      await wrapper.get(notNow).trigger('click')
      await flushPromises()
      expect(api.sendAgentChat).toHaveBeenCalledTimes(2)
      expect(wrapper.text()).not.toContain('A soft wood.')
      expect(wrapper.findAll('.msg.user')).toHaveLength(1)
      expect(composerText(wrapper)).toBe('half a thought')
    })

    it('changes the last message from the composer, in place of it and its answer', async () => {
      const wrapper = await factory(plain, [plain])
      await flushPromises()
      await exchange(wrapper, 'What is oak?', 'A hard wood.')
      await exchange(wrapper, 'And beach?', 'Sand by the sea.')
      await wrapper.find('textarea').setValue('half a thought')
      const editing = '[data-testid="composer-editing"]'

      await wrapper.get('[data-testid="chat-edit-last"]').trigger('click')
      await flushPromises()
      // The message stands in the composer, and nothing has been sent or removed.
      expect(composerText(wrapper)).toBe('And beach?')
      expect(wrapper.find(editing).exists()).toBe(true)
      expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(false)
      expect(wrapper.text()).toContain('Sand by the sea.')
      expect(api.sendChat).toHaveBeenCalledTimes(2)

      // Escape lets it be: the half-written message is back.
      await wrapper.find('textarea').trigger('keydown', { key: 'Escape' })
      await flushPromises()
      expect(wrapper.find(editing).exists()).toBe(false)
      expect(composerText(wrapper)).toBe('half a thought')
      expect(wrapper.find('[data-testid="chat-next"]').exists()).toBe(true)

      // Changed and sent, it takes the place of the old message and its answer.
      await wrapper.get('[data-testid="chat-edit-last"]').trigger('click')
      await flushPromises()
      await wrapper.find('textarea').setValue('And beech?')
      await wrapper.find('button.btn-primary').trigger('click')
      await flushPromises()
      expect(api.sendChat).toHaveBeenCalledTimes(3)
      expect(lastWire()).toEqual([
        { role: 'user', content: 'What is oak?' },
        { role: 'assistant', content: 'A hard wood.' },
        { role: 'user', content: 'And beech?' },
      ])
      expect(wrapper.text()).not.toContain('Sand by the sea.')
      expect(wrapper.text()).not.toContain('And beach?')
      expect(wrapper.find(editing).exists()).toBe(false)
      expect(composerText(wrapper)).toBe('half a thought')

      await answerWith('Also a hard wood.')
      expect(wrapper.findAll('.msg.user')).toHaveLength(2)
      expect(wrapper.text()).toContain('Also a hard wood.')
    })

    it('ends a change with a new chat, and starts that chat with an empty composer', async () => {
      const wrapper = await factory(plain, [plain])
      await flushPromises()
      await exchange(wrapper, 'What is oak?', 'A hard wood.')
      await wrapper.find('textarea').setValue('half a thought')
      await wrapper.get('[data-testid="chat-edit-last"]').trigger('click')
      await flushPromises()
      expect(composerText(wrapper)).toBe('What is oak?')

      await wrapper.get('[data-testid="chat-new-thread"]').trigger('click')
      await flushPromises()
      expect(wrapper.find('[data-testid="composer-editing"]').exists()).toBe(false)
      expect(composerText(wrapper)).toBe('')

      // What is sent there is the first message of the new chat.
      await wrapper.find('textarea').setValue('What is beech?')
      await wrapper.find('button.btn-primary').trigger('click')
      await flushPromises()
      expect(lastWire()).toEqual([{ role: 'user', content: 'What is beech?' }])
    })

    it('offers to check the sources only in a project that searches the web', async () => {
      const web = { ...plain, webSearch: true }
      const wrapper = await factory(web, [web])
      await flushPromises()
      await exchange(wrapper, 'What is oak?', 'A hard wood.')
      expect(wrapper.find('[data-testid="chat-next-sources"]').exists()).toBe(true)

      const offline = await factory(plain, [plain])
      await flushPromises()
      await exchange(offline, 'What is oak?', 'A hard wood.')
      expect(offline.find('[data-testid="chat-next-sources"]').exists()).toBe(false)
    })
  })
})
