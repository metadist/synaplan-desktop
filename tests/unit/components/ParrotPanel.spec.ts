import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { defineComponent, h, ref } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import type {
  CatalogEntry,
  ModelCatalog,
  ParrotAdvice,
  Project,
  ProjectModels,
  ProjectPatch,
} from '@/services/tauri'

vi.mock('@/services/tauri', () => ({
  listProjects: vi.fn(),
  applyDefaultModels: vi.fn().mockRejectedValue({ code: 'network', message: 'offline' }),
  updateProject: vi.fn(),
  parrotAdvise: vi.fn(),
  parrotAsk: vi.fn(),
  asCommandError: (e: unknown) =>
    e && typeof e === 'object' && 'code' in e ? e : { code: 'unexpected', message: String(e) },
}))

import ParrotPanel from '@/components/parrot/ParrotPanel.vue'
import { useProjectsStore } from '@/stores/projects'
import * as api from '@/services/tauri'

const BERLIN = 'acme:berlin:chat'
const DALLAS = 'other:dallas:chat'
const READER = 'acme:reader:analyze'
const WHISPER = 'other:whisper:voice'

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

function entry(id: string, name: string, facts: Partial<CatalogEntry> = {}): CatalogEntry {
  const [service, providerId] = id.split(':')
  return { id, providerId, service, name, available: true, unavailableReason: null, ...facts }
}

const catalog: ModelCatalog = {
  slots: {
    chat: [
      entry(DALLAS, 'Dallas', { country: 'US' }),
      entry(BERLIN, 'Berlin', { country: 'DE', effortLevels: ['low', 'medium', 'high'] }),
    ],
    voice: [entry(WHISPER, 'Whisper', { country: 'US' })],
    speak: [],
    vision: [],
    image: [],
    video: [],
    embed: [],
    docs: [entry(READER, 'Reader', { country: 'DE' })],
  },
  sources: {
    chat: 'catalog',
    voice: 'catalog',
    speak: 'none',
    vision: 'none',
    image: 'none',
    video: 'none',
    embed: 'none',
    docs: 'catalog',
  },
  catalogMissing: false,
}

function project(id: string, models: Partial<ProjectModels> = {}): Project {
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
    thinkingEffort: null,
    projectDir: `/home/u/Synaplan/projects/${id}`,
    notesDir: `/home/u/Synaplan/projects/${id}/notes`,
    outDir: `/home/u/Synaplan/projects/${id}/out`,
  }
}

function team(extra: Partial<ParrotAdvice> = {}): ParrotAdvice {
  return {
    picks: [
      { slot: 'chat', id: BERLIN, reasons: ['in_europe', 'thinks'] },
      { slot: 'docs', id: READER, reasons: ['in_europe', 'only_choice'] },
    ],
    effort: 'high',
    unfilled: ['voice'],
    withoutPlace: 1,
    reply: null,
    answeredBy: null,
    ...extra,
  }
}

const anywhere = team({
  picks: [{ slot: 'chat', id: DALLAS, reasons: ['best_quality'] }],
  effort: null,
  unfilled: [],
  withoutPlace: 0,
})

/** A promise the test settles when it wants to. */
function deferred<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

const START = project('p1', { chat: DALLAS, docs: READER })

/** The panel as the Models screen holds it: the project comes from the store. */
async function factory(open = true, projects: Project[] = [START]) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  vi.mocked(api.listProjects).mockResolvedValue({
    projects,
    activeId: projects[0].id,
    personalId: projects[0].id,
  })
  const store = useProjectsStore()
  await store.load()
  const Host = defineComponent({
    setup() {
      const shown = ref(open)
      return () =>
        h(ParrotPanel, {
          project: store.active,
          catalog,
          open: shown.value,
          'onUpdate:open': (next: boolean) => {
            shown.value = next
          },
        })
    },
  })
  const wrapper = mount(Host, { global: { plugins: [pinia, i18n] } })
  await flushPromises()
  return { wrapper, store }
}

describe('ParrotPanel', () => {
  beforeEach(() => {
    vi.mocked(api.parrotAdvise).mockReset()
    vi.mocked(api.parrotAdvise).mockResolvedValue(team())
    vi.mocked(api.parrotAsk).mockReset()
    vi.mocked(api.updateProject).mockReset()
    // The store keeps what the app answers: the project with the patch in it.
    vi.mocked(api.updateProject).mockImplementation(async (id: string, patch: ProjectPatch) => {
      const now = useProjectsStore().projects.find((p) => p.id === id) ?? START
      return {
        ...now,
        models: patch.models ?? now.models,
        thinkingEffort:
          patch.thinkingEffort === undefined ? now.thinkingEffort : patch.thinkingEffort || null,
      }
    })
  })

  it('asks nothing until it is opened', async () => {
    const { wrapper } = await factory(false)

    expect(api.parrotAdvise).not.toHaveBeenCalled()
    expect(wrapper.find('[data-testid="parrot-team"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="parrot-toggle"]').attributes('aria-expanded')).toBe('false')

    await wrapper.get('[data-testid="parrot-toggle"]').trigger('click')
    await flushPromises()

    // Unanswered questions stand for their first choice.
    expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
    expect(api.parrotAdvise).toHaveBeenCalledWith({
      work: 'everyday',
      place: 'anywhere',
      priority: 'best',
    })
    expect(wrapper.get('[data-testid="parrot-toggle"]').attributes('aria-expanded')).toBe('true')
    expect(wrapper.find('[data-testid="parrot-team"]').exists()).toBe(true)
    expect(api.updateProject).not.toHaveBeenCalled()
  })

  it('names a model for each use with its reasons, and says what it left out', async () => {
    const { wrapper } = await factory()

    const chat = wrapper.get('[data-testid="parrot-pick-chat"]').text()
    expect(chat).toContain('Chat')
    expect(chat).toContain('Berlin')
    expect(chat).toContain('Runs in Europe')
    expect(chat).toContain('Thinks before it answers')
    expect(chat).not.toContain('in use')
    expect(chat).not.toContain(BERLIN)

    // The project already reads documents with this model.
    const docs = wrapper.get('[data-testid="parrot-pick-docs"]').text()
    expect(docs).toContain('Reader')
    expect(docs).toContain('in use')
    expect(docs).toContain('The only one that fits')

    // A use where nothing fits is named, not filled with something else.
    expect(wrapper.get('[data-testid="parrot-unfilled-voice"]').text()).toContain(
      'No model fits these answers. This use stays as it is.',
    )
    expect(wrapper.get('[data-testid="parrot-level"]').text()).toBe('Thinking level for Chat: High')
    expect(wrapper.get('[data-testid="parrot-without-place"]').text()).toContain(
      'One model was left out because the workspace does not say where it runs.',
    )
    expect(wrapper.text()).toContain('Nothing has changed yet.')
  })

  it('counts the models it left out for want of a place', async () => {
    vi.mocked(api.parrotAdvise).mockResolvedValue(team({ withoutPlace: 3 }))
    const { wrapper } = await factory()

    expect(wrapper.get('[data-testid="parrot-without-place"]').text()).toContain(
      '3 models were left out',
    )
  })

  it('keeps "Use this team" off until there is a team', async () => {
    const first = deferred<ParrotAdvice>()
    vi.mocked(api.parrotAdvise).mockReturnValueOnce(first.promise)
    const { wrapper } = await factory()

    // Still working it out: there is nothing to use.
    expect(wrapper.get('[data-testid="parrot-team"]').attributes('aria-busy')).toBe('true')
    expect(wrapper.find('[data-testid="parrot-apply"]').exists()).toBe(false)

    // Nothing fits the answers: the button is there and off.
    first.resolve(team({ picks: [], effort: null, unfilled: ['chat', 'docs'], withoutPlace: 0 }))
    await flushPromises()
    expect(wrapper.get('[data-testid="parrot-none"]').text()).toContain(
      'No model in your workspace fits these answers.',
    )
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeDefined()

    // Another answer: off while the new team is worked out, on once it is here.
    const second = deferred<ParrotAdvice>()
    vi.mocked(api.parrotAdvise).mockReturnValueOnce(second.promise)
    await wrapper.get('[data-testid="parrot-place-europe"]').setValue(true)
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeDefined()
    second.resolve(team())
    await flushPromises()
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeUndefined()
    expect(api.updateProject).not.toHaveBeenCalled()
  })

  it('asks again with all three answers, and an older answer does not replace a newer one', async () => {
    vi.mocked(api.parrotAdvise).mockResolvedValueOnce(anywhere)
    const { wrapper } = await factory()
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Dallas')

    const slow = deferred<ParrotAdvice>()
    const quick = deferred<ParrotAdvice>()
    vi.mocked(api.parrotAdvise).mockReturnValueOnce(slow.promise)
    vi.mocked(api.parrotAdvise).mockReturnValueOnce(quick.promise)

    await wrapper.get('[data-testid="parrot-work-legal"]').setValue(true)
    await wrapper.get('[data-testid="parrot-place-europe"]').setValue(true)

    expect(api.parrotAdvise).toHaveBeenLastCalledWith({
      work: 'legal',
      place: 'europe',
      priority: 'best',
    })

    quick.resolve(team())
    await flushPromises()
    // The answer to "legal, anywhere" arrives late and is not shown.
    slow.resolve(anywhere)
    await flushPromises()

    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Berlin')
    expect(wrapper.get('[data-testid="parrot-team"]').attributes('aria-busy')).toBe('false')
  })

  it('writes the whole team in one update, and Undo gives it all back in one more', async () => {
    const { wrapper } = await factory()

    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()

    expect(api.updateProject).toHaveBeenCalledTimes(1)
    expect(api.updateProject).toHaveBeenCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: BERLIN, docs: READER },
      thinkingEffort: 'high',
    })
    expect(wrapper.get('[data-testid="parrot-same"]').text()).toContain(
      'This project already uses this team.',
    )
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('in use')
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeDefined()

    await wrapper.get('[data-testid="parrot-undo"]').trigger('click')
    await flushPromises()

    expect(api.updateProject).toHaveBeenCalledTimes(2)
    expect(api.updateProject).toHaveBeenLastCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: DALLAS, docs: READER },
      thinkingEffort: '',
    })
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="parrot-same"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeUndefined()
  })

  it('leaves the level alone when the team names none and the new Chat model takes it', async () => {
    vi.mocked(api.parrotAdvise).mockResolvedValue(team({ effort: null }))
    const { wrapper, store } = await factory(true, [
      { ...project('p1', { chat: DALLAS, docs: READER }), thinkingEffort: 'medium' },
    ])
    expect(wrapper.find('[data-testid="parrot-level"]').exists()).toBe(false)

    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()

    // Berlin takes "medium": the patch does not touch the level.
    expect(api.updateProject).toHaveBeenCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: BERLIN, docs: READER },
    })
    expect(store.active?.thinkingEffort).toBe('medium')
  })

  it('says so when the team cannot be saved, and has nothing to undo', async () => {
    vi.mocked(api.updateProject).mockRejectedValue({ code: 'project_io', message: 'disk full' })
    const { wrapper } = await factory()

    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()

    expect(wrapper.get('[data-testid="parrot-apply-error"]').attributes('role')).toBe('alert')
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="parrot-apply"]').attributes('disabled')).toBeUndefined()
  })

  it('does not take back a model the person picked by hand after using the team', async () => {
    const { wrapper, store } = await factory()
    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(true)

    // The person picks another Chat model in the list below the card.
    await store.update('p1', { models: { ...EMPTY_MODELS, chat: DALLAS, docs: READER } })
    await flushPromises()

    // Undo would write the old models over that pick: it is no longer offered.
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(false)
    expect(api.updateProject).toHaveBeenCalledTimes(2)
  })

  it('keeps Undo in reach when the team cannot be worked out again', async () => {
    const { wrapper } = await factory()
    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()

    // Another answer, and this time the workspace cannot be reached.
    vi.mocked(api.parrotAdvise).mockRejectedValue({ code: 'network', message: 'offline' })
    await wrapper.get('[data-testid="parrot-place-europe"]').setValue(true)
    await flushPromises()

    expect(wrapper.find('[data-testid="parrot-error"]').exists()).toBe(true)
    expect(wrapper.find('[data-testid="parrot-pick-chat"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="parrot-apply"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(true)

    // An Undo that fails says so, and stays on offer.
    vi.mocked(api.updateProject).mockRejectedValueOnce({ code: 'project_io', message: 'disk full' })
    await wrapper.get('[data-testid="parrot-undo"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[data-testid="parrot-apply-error"]').attributes('role')).toBe('alert')
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(true)

    await wrapper.get('[data-testid="parrot-undo"]').trigger('click')
    await flushPromises()

    expect(api.updateProject).toHaveBeenLastCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: DALLAS, docs: READER },
      thinkingEffort: '',
    })
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="parrot-apply-error"]').exists()).toBe(false)
  })

  it('waits while a model picked by hand is being saved, and does not write over it', async () => {
    const { wrapper, store } = await factory()
    const byHand = deferred<Project>()
    vi.mocked(api.updateProject).mockReturnValueOnce(byHand.promise)

    // The person picks a Voice model in the list below the card.
    const picked = { ...START.models, voice: WHISPER }
    const saved = store.update('p1', { models: picked })
    await flushPromises()

    const apply = wrapper.get('[data-testid="parrot-apply"]')
    expect(apply.attributes('disabled')).toBeDefined()
    await apply.trigger('click')
    expect(api.updateProject).toHaveBeenCalledTimes(1)

    byHand.resolve({ ...START, models: picked })
    await saved
    await flushPromises()

    // The team is written on top of that pick, not instead of it.
    expect(apply.attributes('disabled')).toBeUndefined()
    await apply.trigger('click')
    await flushPromises()
    expect(api.updateProject).toHaveBeenLastCalledWith('p1', {
      models: { ...EMPTY_MODELS, chat: BERLIN, docs: READER, voice: WHISPER },
      thinkingEffort: 'high',
    })
  })

  it('has nothing to give back to another project', async () => {
    const { wrapper, store } = await factory(true, [START, project('p2', { chat: BERLIN })])
    await wrapper.get('[data-testid="parrot-apply"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(true)

    store.activeId = 'p2'
    await flushPromises()

    expect(wrapper.find('[data-testid="parrot-undo"]').exists()).toBe(false)
  })

  describe('the first question and what the project is for', () => {
    const forLaw: Project = { ...project('p1', { chat: DALLAS }), purpose: 'legal' }
    const forData: Project = { ...project('p2', { chat: DALLAS }), purpose: 'data' }
    const answers = (work: string) => ({ work, place: 'anywhere', priority: 'best' })
    const checked = (wrapper: Awaited<ReturnType<typeof factory>>['wrapper'], work: string) =>
      (wrapper.get(`[data-testid="parrot-work-${work}"]`).element as HTMLInputElement).checked

    it('starts from what the project is for', async () => {
      const { wrapper } = await factory(true, [forLaw])
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('legal'))
      expect(checked(wrapper, 'legal')).toBe(true)
    })

    it('stands for everyday questions in a project that does not say', async () => {
      const { wrapper } = await factory()
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('everyday'))
      expect(checked(wrapper, 'everyday')).toBe(true)
    })

    it('follows a new answer of the project while the person has given none', async () => {
      const { wrapper, store } = await factory(true, [forLaw])
      store.projects = [{ ...forLaw, purpose: 'data' }]
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('data'))
      expect(checked(wrapper, 'data')).toBe(true)

      // Taken back, the question stands for its first choice again.
      store.projects = [{ ...forLaw, purpose: null }]
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('everyday'))
    })

    it('keeps the answer the person gave, whatever the project says afterwards', async () => {
      const { wrapper, store } = await factory(true, [forLaw])
      await wrapper.get('[data-testid="parrot-work-study"]').setValue(true)
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('study'))

      store.projects = [{ ...forLaw, purpose: 'data' }]
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
      expect(checked(wrapper, 'study')).toBe(true)
    })

    it("makes the answer of the project the person's own with a click on it", async () => {
      const { wrapper, store } = await factory(true, [forLaw])
      // The choice is set already, so the click changes nothing and no
      // `change` follows it.
      const changed = vi.fn()
      const legal = wrapper.get('[data-testid="parrot-work-legal"]')
      legal.element.addEventListener('change', changed)
      await legal.trigger('click')
      await flushPromises()
      expect(changed).not.toHaveBeenCalled()
      // The same answer: nothing is worked out again.
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)

      store.projects = [{ ...forLaw, purpose: 'data' }]
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
      expect(checked(wrapper, 'legal')).toBe(true)
    })

    it('works a team out once for a click on another answer', async () => {
      const { wrapper } = await factory(true, [forLaw])
      // A click on a choice that is not set is followed by its `change`. The
      // test page is not part of a document, so the second one is sent here.
      const study = wrapper.get('[data-testid="parrot-work-study"]')
      await study.trigger('click')
      await study.trigger('change')
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('study'))
      expect(checked(wrapper, 'study')).toBe(true)
    })

    it('drops a team still on its way when another project is for something else', async () => {
      const forLawTeam = deferred<ParrotAdvice>()
      const forDataTeam = deferred<ParrotAdvice>()
      vi.mocked(api.parrotAdvise).mockReturnValueOnce(forLawTeam.promise)
      vi.mocked(api.parrotAdvise).mockReturnValueOnce(forDataTeam.promise)
      const { wrapper, store } = await factory(true, [forLaw, forData])
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('legal'))

      // The other project is opened before the first team has arrived.
      store.activeId = 'p2'
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('data'))
      expect(checked(wrapper, 'data')).toBe(true)

      // The team for "legal" arrives late and is not shown.
      forLawTeam.resolve(team())
      await flushPromises()
      expect(wrapper.find('[data-testid="parrot-pick-chat"]').exists()).toBe(false)

      forDataTeam.resolve(anywhere)
      await flushPromises()
      expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Dallas')
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
    })

    it('drops a team still on its way when this project says something else', async () => {
      const forLawTeam = deferred<ParrotAdvice>()
      vi.mocked(api.parrotAdvise).mockReturnValueOnce(forLawTeam.promise)
      const { wrapper, store } = await factory(true, [forLaw])

      store.projects = [{ ...forLaw, purpose: 'data' }]
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('data'))

      forLawTeam.resolve(anywhere)
      await flushPromises()
      // The second reply is the team of the beforeEach, with Berlin for Chat.
      expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Berlin')
      expect(checked(wrapper, 'data')).toBe(true)
    })

    it('lets the first question follow the project while a team could not be worked out', async () => {
      vi.mocked(api.parrotAdvise).mockRejectedValueOnce({ code: 'network', message: 'offline' })
      const { wrapper, store } = await factory(true, [forLaw, forData])
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)

      store.activeId = 'p2'
      await flushPromises()
      // Nothing is asked by itself; "try again" asks for the project on screen.
      expect(api.parrotAdvise).toHaveBeenCalledTimes(1)
      expect(checked(wrapper, 'data')).toBe(true)
    })

    it('answers for another project anew, also after an answer for the one before', async () => {
      const { wrapper, store } = await factory(true, [forLaw, forData, project('p3')])
      await wrapper.get('[data-testid="parrot-work-study"]').setValue(true)
      await flushPromises()

      store.activeId = 'p2'
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('data'))
      expect(checked(wrapper, 'data')).toBe(true)

      store.activeId = 'p3'
      await flushPromises()
      expect(api.parrotAdvise).toHaveBeenLastCalledWith(answers('everyday'))
    })

    it('asks nothing for a closed help when the project changes', async () => {
      const { store } = await factory(false, [forLaw, forData])
      store.activeId = 'p2'
      await flushPromises()
      expect(api.parrotAdvise).not.toHaveBeenCalled()
    })
  })

  it('sends a typed question with the answers and the language, and shows who answered', async () => {
    vi.mocked(api.parrotAsk).mockResolvedValue(
      team({
        picks: [{ slot: 'chat', id: DALLAS, reasons: ['low_cost'] }],
        effort: null,
        reply: 'Dallas costs a tenth of Berlin, but it does not run in Europe.',
        answeredBy: 'Berlin',
      }),
    )
    const { wrapper } = await factory()
    await wrapper.get('[data-testid="parrot-place-europe"]').setValue(true)
    await flushPromises()

    expect(wrapper.get('[data-testid="parrot-ask-note"]').text()).toBe(
      'Berlin answers. It gets your question, your three answers and the list of models. Nothing from this project is sent.',
    )
    expect(wrapper.get('[data-testid="parrot-ask"]').attributes('disabled')).toBeDefined()

    await wrapper
      .get('[data-testid="parrot-question-input"]')
      .setValue('  why not the cheaper one?  ')
    await wrapper.get('[data-testid="parrot-question"]').trigger('submit')
    await flushPromises()

    expect(api.parrotAsk).toHaveBeenCalledTimes(1)
    expect(api.parrotAsk).toHaveBeenCalledWith(
      { work: 'everyday', place: 'europe', priority: 'best' },
      'why not the cheaper one?',
      'en',
      { picks: { chat: BERLIN, docs: READER }, effort: 'high' },
    )
    expect(wrapper.get('[data-testid="parrot-reply"]').text()).toContain(
      'Dallas costs a tenth of Berlin',
    )
    expect(wrapper.get('[data-testid="parrot-answered-by"]').text()).toBe('Answered by Berlin')
    // The team is the one the answer left, and still only a recommendation.
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Dallas')
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Lowest cost')
    expect(api.updateProject).not.toHaveBeenCalled()
  })

  it('asks the model the team now names, about the team on screen', async () => {
    vi.mocked(api.parrotAsk).mockResolvedValue(
      team({
        picks: [
          { slot: 'chat', id: DALLAS, reasons: ['low_cost'] },
          { slot: 'docs', id: READER, reasons: ['in_europe', 'only_choice'] },
        ],
        effort: null,
        reply: 'Dallas is the cheaper one.',
        answeredBy: 'Berlin',
      }),
    )
    const { wrapper } = await factory()
    const ask = async (question: string) => {
      await wrapper.get('[data-testid="parrot-question-input"]').setValue(question)
      await wrapper.get('[data-testid="parrot-question"]').trigger('submit')
      await flushPromises()
    }

    await ask('which one costs less?')
    // The answer moved Chat to Dallas, so Dallas is who the next question goes to.
    expect(wrapper.get('[data-testid="parrot-ask-note"]').text()).toContain('Dallas answers.')

    await ask('and is it fast?')

    expect(api.parrotAsk).toHaveBeenCalledTimes(2)
    expect(vi.mocked(api.parrotAsk).mock.calls[0][3]).toEqual({
      picks: { chat: BERLIN, docs: READER },
      effort: 'high',
    })
    // The answer left the team without a level, and the window says so.
    expect(vi.mocked(api.parrotAsk).mock.calls[1][3]).toEqual({
      picks: { chat: DALLAS, docs: READER },
      effort: '',
    })
  })

  it('has nobody to ask when no Chat model fits the answers', async () => {
    vi.mocked(api.parrotAdvise).mockResolvedValue(
      team({
        picks: [{ slot: 'docs', id: READER, reasons: ['only_choice'] }],
        effort: null,
        unfilled: ['chat'],
      }),
    )
    const { wrapper } = await factory()

    expect(wrapper.get('[data-testid="parrot-ask-nobody"]').text()).toBe(
      'No Chat model fits these answers, so there is nobody to ask.',
    )
    const input = wrapper.get('[data-testid="parrot-question-input"]')
    expect(input.attributes('disabled')).toBeDefined()

    await wrapper.get('[data-testid="parrot-question"]').trigger('submit')
    await flushPromises()

    expect(api.parrotAsk).not.toHaveBeenCalled()
  })

  it.each([
    ['parrot_timeout', 'The model took too long to answer. Try again.'],
    ['parrot_no_answer', 'The model gave no answer. Try again, or ask in other words.'],
  ])('keeps the team and says why when a question ends with %s', async (code, words) => {
    vi.mocked(api.parrotAsk).mockRejectedValue({ code, message: 'from the app' })
    const { wrapper } = await factory()

    await wrapper.get('[data-testid="parrot-question-input"]').setValue('why this one?')
    await wrapper.get('[data-testid="parrot-question"]').trigger('submit')
    await flushPromises()

    expect(wrapper.get('[data-testid="parrot-ask-error"]').text()).toBe(words)
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Berlin')
    expect(wrapper.find('[data-testid="parrot-reply"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="parrot-ask"]').attributes('disabled')).toBeUndefined()
  })

  it('says so when no team can be worked out, and tries again on request', async () => {
    vi.mocked(api.parrotAdvise).mockRejectedValueOnce({ code: 'network', message: 'offline' })
    const { wrapper } = await factory()

    const failed = wrapper.get('[data-testid="parrot-error"]')
    expect(failed.text()).toContain('The team could not be worked out.')
    expect(failed.text()).toContain('Could not reach that Synaplan address.')
    expect(wrapper.find('[data-testid="parrot-apply"]').exists()).toBe(false)

    await failed.get('button').trigger('click')
    await flushPromises()

    expect(api.parrotAdvise).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-testid="parrot-error"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="parrot-pick-chat"]').text()).toContain('Berlin')
  })
})
