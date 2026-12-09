import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { KeepAlive, defineComponent, h, ref } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import type { CatalogEntry, ModelCatalog, Project, ProjectModels } from '@/services/tauri'

vi.mock('@/services/tauri', () => ({
  MODEL_SLOTS: ['chat', 'voice', 'speak', 'vision', 'image', 'video', 'embed', 'docs'],
  listProjects: vi.fn(),
  applyDefaultModels: vi.fn().mockRejectedValue({ code: 'network', message: 'offline' }),
  updateProject: vi.fn(),
  getModelCatalog: vi.fn(),
  getModelSpeed: vi.fn(),
  parrotAdvise: vi.fn(),
  parrotAsk: vi.fn(),
  researchCapabilities: vi.fn().mockResolvedValue(null),
  asCommandError: (e: unknown) =>
    e && typeof e === 'object' && 'code' in e ? e : { code: 'unexpected', message: String(e) },
}))

import ModelsView from '@/views/ModelsView.vue'
import { useProjectsStore } from '@/stores/projects'
import { useUiStore } from '@/stores/ui'
import * as api from '@/services/tauri'

const EMPTY_MODELS: ProjectModels = {
  chat: '',
  voice: '',
  speak: '',
  vision: '',
  image: '',
  video: '',
  embed: '',
  docs: '',
  chatLegacyProviderId: null,
}

function project(
  id: string,
  models: Partial<ProjectModels> = {},
  thinkingEffort: string | null = null,
): Project {
  return {
    id,
    slug: id,
    name: 'Work',
    kind: 'project',
    createdAt: '2026-09-10T00:00:00Z',
    updatedAt: '2026-09-10T00:00:00Z',
    dictationLanguage: 'en',
    defaultAssistantId: null,
    assistantIds: [],
    enabledSkills: [],
    models: { ...EMPTY_MODELS, ...models },
    knowledgeFolder: `DESKTOP:${id}`,
    webSearch: false,
    thinkingEffort,
    projectDir: `/home/u/Synaplan/projects/${id}`,
    notesDir: `/home/u/Synaplan/projects/${id}/notes`,
    outDir: `/home/u/Synaplan/projects/${id}/out`,
  }
}

function entry(id: string, extra: Partial<CatalogEntry> = {}): CatalogEntry {
  const [service, providerId] = id.split(':')
  return {
    id,
    providerId,
    service,
    name: '',
    available: true,
    unavailableReason: null,
    ...extra,
  }
}

function catalog(partial: Partial<ModelCatalog['slots']> = {}, missing = false): ModelCatalog {
  const slots: ModelCatalog['slots'] = {
    chat: [],
    voice: [],
    speak: [],
    vision: [],
    image: [],
    video: [],
    embed: [],
    docs: [],
    ...partial,
  }
  const source = missing ? 'none' : 'catalog'
  return {
    slots,
    sources: {
      chat: source,
      voice: source,
      speak: source,
      vision: source,
      image: source,
      video: source,
      embed: source,
      docs: source,
    },
    catalogMissing: missing,
  }
}

const fullCatalog = catalog({
  chat: [
    entry('openai:gpt-4o-mini:chat'),
    entry('ollama:llama3.2:chat'),
    entry('anthropic:x-large:chat', {
      available: false,
      unavailableReason: 'Provider key missing',
    }),
  ],
  embed: [entry('ollama:bge-m3:vectorize')],
  docs: [entry('openai:gpt-4o:docs')],
})

const perMillion = { priceKnown: true, priceInUnit: 'per1M', priceOutUnit: 'per1M' }
const THINKER = 'acme:thinker:chat'
const DEEP = 'acme:deep:chat'
const PLAIN = 'own:plain:chat'

/** A list from a workspace that publishes facts about its models. */
const factsCatalog = catalog({
  chat: [
    entry(THINKER, {
      name: 'Thinker',
      description: 'Careful with long documents.',
      quality: 9,
      country: 'DE',
      ...perMillion,
      priceIn: 3,
      priceOut: 15,
      effortLevels: ['low', 'medium', 'high'],
    }),
    entry(DEEP, {
      name: 'Deep',
      country: 'US',
      ...perMillion,
      priceIn: 15,
      priceOut: 75,
      effortLevels: ['high', 'max'],
    }),
    entry(PLAIN, { name: 'Plain', local: true, priceKnown: false }),
  ],
  docs: [entry('openai:gpt-4o:docs', { country: 'US', priceKnown: false })],
})

/** `before` runs with the stores in place and the screen not yet on it. */
async function factory(active: Project, before: () => void = () => {}) {
  const pinia = createPinia()
  setActivePinia(pinia)
  before()
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  vi.mocked(api.listProjects).mockResolvedValue({
    projects: [active],
    activeId: active.id,
    personalId: active.id,
  })
  await useProjectsStore().load()
  const wrapper = mount(ModelsView, {
    global: { plugins: [pinia, i18n], stubs: { teleport: true } },
  })
  await flushPromises()
  return wrapper
}

describe('ModelsView', () => {
  beforeEach(() => {
    vi.mocked(api.listProjects).mockClear()
    vi.mocked(api.updateProject).mockReset()
    vi.mocked(api.getModelCatalog).mockReset()
    vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: fullCatalog, rebound: false })
    vi.mocked(api.getModelSpeed).mockReset()
    vi.mocked(api.getModelSpeed).mockResolvedValue({})
    vi.mocked(api.parrotAdvise).mockReset()
    vi.mocked(api.parrotAdvise).mockResolvedValue({
      picks: [{ slot: 'chat', id: 'ollama:llama3.2:chat', reasons: ['own_machines'] }],
      effort: null,
      unfilled: [],
      withoutPlace: 0,
      reply: null,
      answeredBy: null,
    })
  })

  it('renders all eight slots with the provider id, never the catalog key', async () => {
    const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

    for (const slot of ['chat', 'voice', 'speak', 'vision', 'image', 'video', 'embed', 'docs']) {
      expect(wrapper.find(`[data-testid="slot-${slot}"]`).exists()).toBe(true)
    }
    const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
    expect(select.value).toBe('openai:gpt-4o-mini:chat')
    const chatCard = wrapper.get('[data-testid="slot-chat"]')
    expect(chatCard.text()).toContain('gpt-4o-mini')
    expect(chatCard.text()).not.toContain('openai:gpt-4o-mini:chat')
    expect(chatCard.text()).not.toMatch(/DEFAULTMODEL|VECTORIZE|SOUND2TEXT/)
    expect(wrapper.text()).toContain('Data is processed only by the models you picked')
  })

  it('the "Stay in this world" chip explains itself when clicked', async () => {
    const wrapper = await factory(
      project('p1', {
        chat: 'openai:gpt-4o-mini:chat',
        voice: 'groq:whisper:voice',
        embed: 'ollama:bge-m3:vectorize',
        docs: 'openai:gpt-4o:docs',
      }),
    )

    const chip = wrapper.get('[data-testid="world-chip"]')
    expect(chip.text()).toContain('Stay in this world')
    expect(wrapper.find('[data-testid="world-card"]').exists()).toBe(false)

    await chip.trigger('click')
    expect(wrapper.get('[data-testid="world-card"]').text()).toContain(
      'stays between your computer and these AI models',
    )
    await chip.trigger('click')
    expect(wrapper.find('[data-testid="world-card"]').exists()).toBe(false)
  })

  it('persists a pick as the catalog key on the project', async () => {
    const p = project('p1')
    vi.mocked(api.updateProject).mockResolvedValue({
      ...p,
      models: { ...EMPTY_MODELS, docs: 'openai:gpt-4o:docs' },
    })
    const wrapper = await factory(p)

    await wrapper.get('[data-testid="slot-docs-select"]').setValue('openai:gpt-4o:docs')
    await flushPromises()

    expect(api.updateProject).toHaveBeenCalledWith('p1', {
      models: { ...EMPTY_MODELS, docs: 'openai:gpt-4o:docs' },
    })
  })

  it('locks Index files to the workspace search model', async () => {
    const wrapper = await factory(project('p1', { embed: 'ollama:bge-m3:vectorize' }))
    const select = wrapper.get('[data-testid="slot-embed-select"]').element as HTMLSelectElement
    expect(select.disabled).toBe(true)
    expect(select.value).toBe('ollama:bge-m3:vectorize')
    expect(wrapper.get('[data-testid="slot-embed"]').text()).toMatch(/workspace uses to search/i)
  })

  it('shows an unavailable model as disabled with its reason and never substitutes', async () => {
    const wrapper = await factory(project('p1', { chat: 'anthropic:x-large:chat' }))

    const option = wrapper
      .findAll('[data-testid="slot-chat-select"] option')
      .find((o) => (o.element as HTMLOptionElement).value === 'anthropic:x-large:chat')
    expect(option).toBeDefined()
    expect((option!.element as HTMLOptionElement).disabled).toBe(true)
    expect(wrapper.get('[data-testid="slot-chat-status"]').text()).toContain('Provider key missing')
    expect(api.updateProject).not.toHaveBeenCalled()
  })

  it('keeps a pick the workspace no longer offers visible instead of dropping it', async () => {
    const wrapper = await factory(project('p1', { chat: 'groq:gone-model:chat' }))

    const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
    expect(select.value).toBe('groq:gone-model:chat')
    expect(wrapper.get('[data-testid="slot-chat-status"]').text()).toContain('gone-model')
    expect(api.updateProject).not.toHaveBeenCalled()
  })

  it('says so when the workspace has no catalog yet and keeps the picks', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: catalog({}, true),
      rebound: false,
    })
    const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

    expect(wrapper.find('[data-testid="models-missing"]').exists()).toBe(true)
    const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
    expect(select.value).toBe('openai:gpt-4o-mini:chat')
    expect(wrapper.get('[data-testid="slot-chat"]').text()).toContain('gpt-4o-mini')
  })

  it('remembers a flat-list chat pick as a legacy provider id', async () => {
    const flat = catalog({ chat: [entry('openai:gpt-4o-mini', { id: 'gpt-4o-mini' })] }, true)
    flat.sources.chat = 'flat_models'
    vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: flat, rebound: false })
    const p = project('p1')
    vi.mocked(api.updateProject).mockResolvedValue(p)
    const wrapper = await factory(p)

    await wrapper.get('[data-testid="slot-chat-select"]').setValue('gpt-4o-mini')
    await flushPromises()

    expect(api.updateProject).toHaveBeenCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: 'gpt-4o-mini', chatLegacyProviderId: 'gpt-4o-mini' },
    })
  })

  it('reloads the project when the catalog upgraded a legacy pick', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: fullCatalog, rebound: true })
    await factory(project('p1', { chat: 'gpt-4o-mini', chatLegacyProviderId: 'gpt-4o-mini' }))

    expect(api.listProjects).toHaveBeenCalledTimes(2)
  })

  it('shows a retry banner when the catalog cannot be loaded', async () => {
    vi.mocked(api.getModelCatalog).mockRejectedValue({
      code: 'network',
      message: 'offline',
    })
    const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

    expect(wrapper.find('[data-testid="models-error"]').exists()).toBe(true)
    const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
    expect(select.value).toBe('openai:gpt-4o-mini:chat')

    vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: fullCatalog, rebound: false })
    await wrapper.get('[data-testid="models-error"] button').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="models-error"]').exists()).toBe(false)
  })

  describe('with a workspace that publishes facts', () => {
    beforeEach(() => {
      vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: factsCatalog, rebound: false })
    })

    it('says under the pick where it runs, what it costs and how fast it was here', async () => {
      vi.mocked(api.getModelSpeed).mockResolvedValue({
        [THINKER]: { firstWordMs: 840, wordsPerSecond: 45, turns: 12 },
      })
      const wrapper = await factory(project('p1', { chat: THINKER, docs: 'openai:gpt-4o:docs' }))

      const chat = wrapper.get('[data-testid="slot-chat"]')
      expect(chat.text()).toContain('Careful with long documents.')
      expect(chat.get('[data-testid="fact-place"]').text()).toContain('Germany')
      expect(chat.get('[data-testid="fact-cost"]').text()).toContain('Medium')
      expect(chat.get('[data-testid="fact-quality"]').text()).toContain('9 of 10')
      expect(chat.get('[data-testid="fact-speed"]').text()).toContain('about 45 words a second')
      // Speed is measured for Chat only.
      const docs = wrapper.get('[data-testid="slot-docs"]')
      expect(docs.get('[data-testid="fact-place"]').text()).toContain('United States')
      expect(docs.find('[data-testid="fact-speed"]').exists()).toBe(false)
      // A slot without a pick shows no card.
      expect(
        wrapper.get('[data-testid="slot-voice"]').find('[data-testid="model-card"]').exists(),
      ).toBe(false)
      expect(wrapper.find('[data-testid="models-no-facts"]').exists()).toBe(false)
    })

    it('reads the speed again each time the person comes back to the screen', async () => {
      const pinia = createPinia()
      setActivePinia(pinia)
      const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
      const active = project('p1', { chat: THINKER })
      vi.mocked(api.listProjects).mockResolvedValue({
        projects: [active],
        activeId: active.id,
        personalId: active.id,
      })
      await useProjectsStore().load()
      // The app keeps its screens alive and shows one at a time.
      const onModels = ref(true)
      const Screens = defineComponent({
        setup: () => () =>
          h(KeepAlive, null, { default: () => (onModels.value ? h(ModelsView) : h('p')) }),
      })
      const wrapper = mount(Screens, {
        global: { plugins: [pinia, i18n], stubs: { teleport: true } },
      })
      await flushPromises()
      const speedLine = () => wrapper.get('[data-testid="slot-chat"] [data-testid="fact-speed"]')
      expect(speedLine().text()).toContain('Not measured yet')
      expect(api.getModelSpeed).toHaveBeenCalledTimes(1)

      // The person chats, the answers are measured, and they come back.
      onModels.value = false
      await flushPromises()
      vi.mocked(api.getModelSpeed).mockResolvedValue({
        [THINKER]: { firstWordMs: 840, wordsPerSecond: 45, turns: 3 },
      })
      onModels.value = true
      await flushPromises()

      expect(api.getModelSpeed).toHaveBeenCalledTimes(2)
      expect(speedLine().text()).toContain('about 45 words a second')

      // A read that fails keeps the figures that are on screen.
      onModels.value = false
      await flushPromises()
      vi.mocked(api.getModelSpeed).mockRejectedValue({ code: 'unexpected', message: 'boom' })
      onModels.value = true
      await flushPromises()
      expect(speedLine().text()).toContain('about 45 words a second')
    })

    it('says the speed is not measured yet before the first counted answer', async () => {
      const wrapper = await factory(project('p1', { chat: THINKER }))
      expect(wrapper.get('[data-testid="slot-chat"] [data-testid="fact-speed"]').text()).toContain(
        'Not measured yet',
      )
    })

    it('picking a model in the picker saves the slot and closes the picker', async () => {
      const p = project('p1', { chat: THINKER })
      vi.mocked(api.updateProject).mockResolvedValue({
        ...p,
        models: { ...p.models, chat: PLAIN },
      })
      const wrapper = await factory(p)
      expect(wrapper.find('[data-testid="model-picker"]').exists()).toBe(false)

      await wrapper.get('[data-testid="slot-chat-compare"]').trigger('click')
      expect(wrapper.get('[data-testid="model-picker"]').text()).toContain('Models for Chat')
      await wrapper.get('[data-testid="model-filter-ownMachines"]').trigger('click')
      await wrapper.get(`[data-testid="model-use-${PLAIN}"]`).trigger('click')
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledTimes(1)
      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: PLAIN },
      })
      expect(wrapper.find('[data-testid="model-picker"]').exists()).toBe(false)
      const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
      expect(select.value).toBe(PLAIN)
    })

    it('closing the picker saves nothing', async () => {
      const wrapper = await factory(project('p1', { chat: THINKER }))

      await wrapper.get('[data-testid="slot-chat-compare"]').trigger('click')
      await wrapper.get('[data-testid="model-picker-close"]').trigger('click')

      expect(wrapper.find('[data-testid="model-picker"]').exists()).toBe(false)
      expect(api.updateProject).not.toHaveBeenCalled()
    })

    it('changing to a model without the stored thinking level clears it', async () => {
      const p = project('p1', { chat: THINKER }, 'medium')
      vi.mocked(api.updateProject).mockResolvedValue({
        ...p,
        models: { ...p.models, chat: DEEP },
        thinkingEffort: null,
      })
      const wrapper = await factory(p)

      // Deep takes "high" and "max", not "medium".
      await wrapper.get('[data-testid="slot-chat-select"]').setValue(DEEP)
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: DEEP },
        thinkingEffort: '',
      })
    })

    it('changing to a model that takes no level at all clears it, also from the picker', async () => {
      const p = project('p1', { chat: THINKER }, 'high')
      vi.mocked(api.updateProject).mockResolvedValue({
        ...p,
        models: { ...p.models, chat: PLAIN },
        thinkingEffort: null,
      })
      const wrapper = await factory(p)

      await wrapper.get('[data-testid="slot-chat-compare"]').trigger('click')
      await wrapper.get(`[data-testid="model-use-${PLAIN}"]`).trigger('click')
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: PLAIN },
        thinkingEffort: '',
      })
    })

    it('keeps the thinking level when the new model takes it too', async () => {
      const p = project('p1', { chat: THINKER }, 'high')
      vi.mocked(api.updateProject).mockResolvedValue({ ...p, models: { ...p.models, chat: DEEP } })
      const wrapper = await factory(p)

      await wrapper.get('[data-testid="slot-chat-select"]').setValue(DEEP)
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: DEEP },
      })
    })

    it('leaves the thinking level alone when another slot changes', async () => {
      const p = project('p1', { chat: THINKER }, 'medium')
      vi.mocked(api.updateProject).mockResolvedValue(p)
      const wrapper = await factory(p)

      await wrapper.get('[data-testid="slot-docs-select"]').setValue('openai:gpt-4o:docs')
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: THINKER, docs: 'openai:gpt-4o:docs' },
      })
    })

    it('offers the comparison only where there is a choice', async () => {
      const wrapper = await factory(project('p1', { chat: THINKER }))

      expect(wrapper.find('[data-testid="slot-chat-compare"]').exists()).toBe(true)
      // One model for Documents: nothing to compare.
      expect(wrapper.find('[data-testid="slot-docs-compare"]').exists()).toBe(false)
      expect(wrapper.find('[data-testid="slot-voice-compare"]').exists()).toBe(false)
    })
  })

  it('says so when the list carries no facts, and offers no comparison by them', async () => {
    const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

    expect(wrapper.get('[data-testid="models-no-facts"]').text()).toContain(
      'does not publish where its models run',
    )
    expect(wrapper.find('[data-testid="slot-chat-compare"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="model-card"]').exists()).toBe(false)
  })

  it('shows the speed measured here under a pick the workspace says nothing else about', async () => {
    vi.mocked(api.getModelSpeed).mockResolvedValue({
      'openai:gpt-4o-mini:chat': { firstWordMs: 500, wordsPerSecond: 52, turns: 6 },
    })
    const wrapper = await factory(
      project('p1', { chat: 'openai:gpt-4o-mini:chat', docs: 'openai:gpt-4o:docs' }),
    )

    const chat = wrapper.get('[data-testid="slot-chat"]')
    expect(chat.get('[data-testid="fact-speed"]').text()).toContain('about 52 words a second')
    expect(chat.get('[data-testid="fact-place"]').text()).toContain('Not published')
    // A use that is not measured still has nothing to show.
    expect(
      wrapper.get('[data-testid="slot-docs"]').find('[data-testid="model-card"]').exists(),
    ).toBe(false)
  })

  it('offers the comparison by speed when another model was measured here', async () => {
    vi.mocked(api.getModelSpeed).mockResolvedValue({
      'openai:gpt-4o-mini:chat': { firstWordMs: 500, wordsPerSecond: 52, turns: 6 },
    })
    // The pick itself was never measured, and the list carries no facts.
    const wrapper = await factory(project('p1', { chat: 'ollama:llama3.2:chat' }))

    expect(wrapper.find('[data-testid="models-no-facts"]').exists()).toBe(true)
    // Documents has no measured speed: still nothing to compare by.
    expect(wrapper.find('[data-testid="slot-docs-compare"]').exists()).toBe(false)

    await wrapper.get('[data-testid="slot-chat-compare"]').trigger('click')

    const picker = wrapper.get('[data-testid="model-picker"]')
    expect(picker.find('[data-testid="model-filter-fastHere"]').exists()).toBe(true)
    expect(
      picker
        .get('[data-testid="model-option-openai:gpt-4o-mini:chat"]')
        .get('[data-testid="fact-speed"]')
        .text(),
    ).toContain('about 52 words a second')
  })

  describe('help with the choice', () => {
    it('is offered folded, and asks nothing until it is opened', async () => {
      const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

      expect(wrapper.get('[data-testid="parrot"]').text()).toContain('Help me choose')
      expect(wrapper.find('[data-testid="parrot-team"]').exists()).toBe(false)
      expect(api.parrotAdvise).not.toHaveBeenCalled()

      await wrapper.get('[data-testid="parrot-toggle"]').trigger('click')
      await flushPromises()

      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
      expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('llama3.2')
      // Reading a recommendation changes nothing.
      expect(api.updateProject).not.toHaveBeenCalled()
    })

    it('is open when the person asked for it from another screen', async () => {
      const wrapper = await factory(project('p1'), () => useUiStore().askParrot())

      expect(wrapper.get('[data-testid="parrot-toggle"]').attributes('aria-expanded')).toBe('true')
      expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain(
        'Runs on own machines',
      )
      // The wish was for this visit only.
      expect(useUiStore().takeParrotWish()).toBe(false)
    })

    it('puts the team to use through the same update as a pick made by hand', async () => {
      const p = project('p1', { chat: 'openai:gpt-4o-mini:chat' })
      vi.mocked(api.updateProject).mockResolvedValue({
        ...p,
        models: { ...p.models, chat: 'ollama:llama3.2:chat' },
      })
      const wrapper = await factory(p, () => useUiStore().askParrot())

      await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
      await flushPromises()

      expect(api.updateProject).toHaveBeenCalledTimes(1)
      expect(api.updateProject).toHaveBeenCalledWith('p1', {
        models: { ...EMPTY_MODELS, chat: 'ollama:llama3.2:chat' },
      })
      const select = wrapper.get('[data-testid="slot-chat-select"]').element as HTMLSelectElement
      expect(select.value).toBe('ollama:llama3.2:chat')
    })

    it('holds the rows still while the team is being saved', async () => {
      const p = project('p1', { chat: 'openai:gpt-4o-mini:chat' })
      let answer: (saved: Project) => void = () => {}
      vi.mocked(api.updateProject).mockReturnValue(
        new Promise<Project>((resolve) => {
          answer = resolve
        }),
      )
      const wrapper = await factory(p, () => useUiStore().askParrot())
      const off = (id: string) =>
        wrapper.get(`[data-testid="${id}"]`).attributes('disabled') !== undefined
      expect(off('slot-chat-select')).toBe(false)

      await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
      await flushPromises()

      // Each save writes all the models: a pick made now would write over the team.
      expect(off('slot-chat-select')).toBe(true)
      expect(off('slot-voice-select')).toBe(true)
      expect(off('parrot-apply')).toBe(true)

      answer({ ...p, models: { ...p.models, chat: 'ollama:llama3.2:chat' } })
      await flushPromises()

      expect(off('slot-chat-select')).toBe(false)
      expect(api.updateProject).toHaveBeenCalledTimes(1)
    })

    it('holds the team back while a model picked by hand is being saved', async () => {
      const p = project('p1', { chat: 'openai:gpt-4o-mini:chat' })
      let answer: (saved: Project) => void = () => {}
      vi.mocked(api.updateProject).mockReturnValue(
        new Promise<Project>((resolve) => {
          answer = resolve
        }),
      )
      const wrapper = await factory(p, () => useUiStore().askParrot())
      const apply = wrapper.get('[data-testid="parrot-apply"]')
      expect(apply.attributes('disabled')).toBeUndefined()

      await wrapper.get('[data-testid="slot-voice-select"]').setValue('groq:whisper:voice')
      await flushPromises()

      expect(apply.attributes('disabled')).toBeDefined()

      answer({ ...p, models: { ...p.models, voice: 'groq:whisper:voice' } })
      await flushPromises()

      expect(apply.attributes('disabled')).toBeUndefined()
      expect(api.updateProject).toHaveBeenCalledTimes(1)
    })

    it('holds the research roles still too, and says so when their save fails', async () => {
      vi.mocked(api.researchCapabilities).mockResolvedValueOnce({
        enabled: true,
        researchProtocol: 1,
        depths: ['standard'],
        webSearchAvailable: false,
        webSearchProvider: null,
        knowledgeAvailable: true,
        readDocuments: true,
        strictWorld: false,
        maxActiveThorough: 1,
        limits: { standardPerDay: null, thoroughPerDay: null },
      })
      const p = project('p1', { chat: 'openai:gpt-4o-mini:chat' })
      let answer: (saved: Project) => void = () => {}
      vi.mocked(api.updateProject).mockReturnValueOnce(
        new Promise<Project>((resolve) => {
          answer = resolve
        }),
      )
      const wrapper = await factory(p, () => useUiStore().askParrot())
      const reset = wrapper.get('[data-testid="research-team-reset"]')
      expect(reset.attributes('disabled')).toBeUndefined()

      await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
      await flushPromises()
      expect(reset.attributes('disabled')).toBeDefined()

      answer({ ...p, models: { ...p.models, chat: 'ollama:llama3.2:chat' } })
      await flushPromises()
      expect(reset.attributes('disabled')).toBeUndefined()

      vi.mocked(api.updateProject).mockRejectedValueOnce({ code: 'project_io', message: 'disk' })
      await reset.trigger('click')
      await flushPromises()

      expect(api.updateProject).toHaveBeenLastCalledWith('p1', {
        models: {
          ...EMPTY_MODELS,
          chat: 'ollama:llama3.2:chat',
          researchLead: '',
          researchReader: '',
          researchChecker: '',
        },
      })
      expect(wrapper.text()).toContain('Could not read or write project data on this computer.')
      expect(reset.attributes('disabled')).toBeUndefined()
    })

    it('is not offered when the workspace sent no list', async () => {
      vi.mocked(api.getModelCatalog).mockResolvedValue({
        catalog: catalog({}, true),
        rebound: false,
      })
      const wrapper = await factory(project('p1'), () => useUiStore().askParrot())

      expect(wrapper.find('[data-testid="parrot"]').exists()).toBe(false)
      expect(api.parrotAdvise).not.toHaveBeenCalled()
    })
  })

  it('does not blame missing facts when there is no list at all', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({
      catalog: catalog({}, true),
      rebound: false,
    })
    const wrapper = await factory(project('p1', { chat: 'openai:gpt-4o-mini:chat' }))

    expect(wrapper.find('[data-testid="models-missing"]').exists()).toBe(true)
    expect(wrapper.find('[data-testid="models-no-facts"]').exists()).toBe(false)
  })

  it('still shows the models when the speed file cannot be read', async () => {
    vi.mocked(api.getModelCatalog).mockResolvedValue({ catalog: factsCatalog, rebound: false })
    vi.mocked(api.getModelSpeed).mockRejectedValue({ code: 'unexpected', message: 'boom' })
    const wrapper = await factory(project('p1', { chat: THINKER }))

    expect(wrapper.get('[data-testid="slot-chat"] [data-testid="fact-speed"]').text()).toContain(
      'Not measured yet',
    )
  })
})
