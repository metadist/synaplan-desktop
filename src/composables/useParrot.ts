import { computed, ref, watch, type ComputedRef } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import type {
  CatalogEntry,
  ModelCatalog,
  ModelSlot,
  ParrotAdvice,
  ParrotAnswers,
  ParrotShown,
  Project,
  ProjectModels,
  ProjectPatch,
} from '@/services/tauri'
import { useProjectsStore } from '@/stores/projects'
import { useErrorText } from '@/composables/useErrorText'
import { isCatalogKey } from '@/composables/useModelCatalog'
import { keptEffort } from '@/lib/modelFacts'
import { purposeOf } from '@/lib/purposes'

/** The models and the level of a project at one moment. */
interface Held {
  models: ProjectModels
  thinkingEffort: string
}

/**
 * What the project held before a team was put to use, so it can be given back,
 * and what it held right after: the offer stands only while that is unchanged.
 */
interface Before extends Held {
  projectId: string
  after: Held
}

/** The longest question the app sends (`MAX_QUESTION_CHARS` in `consultant.rs`). */
export const PARROT_MAX_QUESTION = 1000

function held(project: Project): Held {
  return { models: { ...project.models }, thinkingEffort: project.thinkingEffort ?? '' }
}

function same(a: Held, b: Held): boolean {
  const keys = Object.keys(a.models) as Array<keyof ProjectModels>
  return a.thinkingEffort === b.thinkingEffort && keys.every((k) => a.models[k] === b.models[k])
}

type Choices = { [K in keyof Required<ParrotAnswers>]: readonly Required<ParrotAnswers>[K][] }

/**
 * The three questions and what each one may be answered with, the first choice
 * being the one an unanswered question stands for. The app reads the same
 * words (`consultant.rs`); `tests/unit/gates/parrotContract.spec.ts` holds the
 * two lists together.
 */
export const PARROT_QUESTIONS = {
  work: ['everyday', 'study', 'legal', 'data'],
  place: ['anywhere', 'europe', 'own'],
  priority: ['best', 'fast', 'cheap'],
} as const satisfies Choices
export type ParrotQuestionKey = keyof typeof PARROT_QUESTIONS

export interface ParrotDeps {
  project: ComputedRef<Project | null | undefined>
  catalog: ComputedRef<ModelCatalog | null>
}

/**
 * The model consultant of the Models screen: three answers give a team from
 * rules, a typed question is answered by a model, and nothing reaches the
 * project until the person says "use this team". One update writes the whole
 * team, and one more gives back what was there before.
 */
export function useParrot(deps: ParrotDeps) {
  const { locale } = useI18n()
  const projects = useProjectsStore()
  const errorText = useErrorText()

  const answers = ref<Required<ParrotAnswers>>({
    work: 'everyday',
    place: 'anywhere',
    priority: 'best',
  })
  const advice = ref<ParrotAdvice | null>(null)
  const loading = ref(false)
  const error = ref('')
  const asking = ref(false)
  const askError = ref('')
  const applyError = ref('')
  const before = ref<Before | null>(null)
  /**
   * A save of the models is running, the team's own or one of a slot row. The
   * team waits for it, as the rows wait for the team (`savingModels`).
   */
  const saving = computed(() => projects.savingModels)
  /** Counts requests, so an answer to an older set of answers is not shown. */
  let asked = 0
  /**
   * The person answered the first question themselves. Until then the project
   * answers it with what it is for, and a project that does not say stands
   * for the first choice.
   */
  let workIsThePersons = false

  function workOfProject(): Required<ParrotAnswers>['work'] {
    return purposeOf(deps.project.value?.purpose) ?? PARROT_QUESTIONS.work[0]
  }

  function followPurpose(): void {
    const work = workOfProject()
    if (!workIsThePersons && answers.value.work !== work) {
      answers.value = { ...answers.value, work }
    }
  }

  function entry(slot: ModelSlot, id: string): CatalogEntry | null {
    return deps.catalog.value?.slots[slot]?.find((e) => e.id === id) ?? null
  }

  function nameOf(slot: ModelSlot, id: string): string {
    const found = entry(slot, id)
    return found?.name || found?.providerId || id
  }

  async function load(): Promise<void> {
    followPurpose()
    const mine = ++asked
    loading.value = true
    // A question still on its way was about other answers: its reply is dropped.
    asking.value = false
    error.value = ''
    askError.value = ''
    try {
      const next = await api.parrotAdvise({ ...answers.value })
      if (mine === asked) {
        advice.value = next
      }
    } catch (e) {
      if (mine === asked) {
        advice.value = null
        error.value = errorText(e)
      }
    } finally {
      if (mine === asked) {
        loading.value = false
      }
    }
  }

  /** Take one answer. A value that is none of the question's choices is ignored. */
  function answer(key: ParrotQuestionKey, value: string): void {
    const choices: readonly string[] = PARROT_QUESTIONS[key]
    if (!choices.includes(value)) {
      return
    }
    // A click on the answer the project gave makes it the person's own.
    workIsThePersons = workIsThePersons || key === 'work'
    if (answers.value[key] === value) {
      return
    }
    answers.value = { ...answers.value, [key]: value }
    void load()
  }

  /** The level the project would hold with this team in use. */
  const levelWithTeam = computed(() => {
    const p = deps.project.value
    const a = advice.value
    if (!p || !a) {
      return ''
    }
    if (a.effort) {
      return a.effort
    }
    // No level from the consultant: the project's own stays where the Chat
    // model of the team takes it, and goes where it does not.
    const chat = a.picks.find((pick) => pick.slot === 'chat')
    return chat ? keptEffort(entry('chat', chat.id), p.thinkingEffort) : (p.thinkingEffort ?? '')
  })

  /** Picks that would change the project. */
  const changes = computed(() => {
    const p = deps.project.value
    return (advice.value?.picks ?? []).filter((pick) => p?.models[pick.slot] !== pick.id)
  })
  const levelChanges = computed(
    () => !!deps.project.value && (deps.project.value.thinkingEffort ?? '') !== levelWithTeam.value,
  )
  const hasTeam = computed(() => (advice.value?.picks.length ?? 0) > 0)
  /** The project already holds this team. */
  const sameAsNow = computed(
    () => hasTeam.value && changes.value.length === 0 && !levelChanges.value,
  )
  const canApply = computed(
    () =>
      !!deps.project.value &&
      hasTeam.value &&
      !sameAsNow.value &&
      !loading.value &&
      !asking.value &&
      !saving.value,
  )
  /**
   * Undo gives back everything the project held. It is offered only while the
   * project still holds what "Use this team" wrote: a model picked by hand
   * since then is the person's newer wish and is not taken back with it.
   */
  const canUndo = computed(() => {
    const p = deps.project.value
    const was = before.value
    return !!p && was !== null && was.projectId === p.id && same(held(p), was.after)
  })
  /** The model a typed question would go to, or '' when none fits. */
  const askedModel = computed(() => {
    const chat = advice.value?.picks.find((pick) => pick.slot === 'chat')
    return chat ? nameOf('chat', chat.id) : ''
  })

  /** One update of the project. The project as it was saved, or null when it was not. */
  async function write(id: string, patch: ProjectPatch): Promise<Project | null> {
    applyError.value = ''
    try {
      return await projects.update(id, patch)
    } catch (e) {
      applyError.value = errorText(e)
      return null
    }
  }

  /** Put the whole team to use: one update of the project. */
  async function apply(): Promise<void> {
    const p = deps.project.value
    const a = advice.value
    if (!p || !a || !canApply.value) {
      return
    }
    const models: ProjectModels = { ...p.models }
    for (const pick of a.picks) {
      models[pick.slot] = pick.id
    }
    const chat = a.picks.find((pick) => pick.slot === 'chat')
    if (chat) {
      // A workspace without a catalog lists bare ids; such a pick is kept as
      // one, so it can become a catalog key once the workspace offers that.
      models.chatLegacyProviderId = isCatalogKey(chat.id) ? null : chat.id
    }
    const patch: ProjectPatch = { models }
    if (levelChanges.value) {
      patch.thinkingEffort = levelWithTeam.value
    }
    const was = held(p)
    const saved = await write(p.id, patch)
    if (saved) {
      before.value = { projectId: p.id, ...was, after: held(saved) }
    }
  }

  /** Give the project back what it held before the team was put to use. */
  async function undo(): Promise<void> {
    const was = before.value
    if (!was || !canUndo.value || saving.value) {
      return
    }
    const saved = await write(was.projectId, {
      models: was.models,
      thinkingEffort: was.thinkingEffort,
    })
    if (saved) {
      before.value = null
    }
  }

  /**
   * One typed question. It goes with the team on screen: an earlier answer
   * may have changed it, and the model named under the field is the Chat pick
   * of that team. The team comes back as the answer leaves it.
   */
  async function ask(question: string): Promise<void> {
    const text = question.trim()
    const shown = advice.value
    if (!text || !shown || asking.value || loading.value || !askedModel.value) {
      return
    }
    // A team without a level says so: an answer may have taken the level
    // back, and the rules must not bring it in again with the next question.
    const team: ParrotShown = { picks: {}, effort: shown.effort ?? '' }
    for (const pick of shown.picks) {
      team.picks[pick.slot] = pick.id
    }
    const mine = ++asked
    asking.value = true
    askError.value = ''
    try {
      const next = await api.parrotAsk({ ...answers.value }, text, locale.value, team)
      if (mine === asked) {
        advice.value = next
      }
    } catch (e) {
      if (mine === asked) {
        askError.value = errorText(e)
      }
    } finally {
      if (mine === asked) {
        asking.value = false
      }
    }
  }

  // What was held belongs to one project: another one has nothing to give back.
  // Its answer to the first question is its own too.
  watch(
    () => deps.project.value?.id,
    () => {
      before.value = null
      applyError.value = ''
      workIsThePersons = false
    },
  )

  // The first question follows when the project says something else about
  // what it is for: another project, or a new answer in this one. A team on
  // screen is worked out again, and so is one still on its way: its reply was
  // for the other answer and is dropped (`asked`).
  watch(
    () => `${deps.project.value?.id ?? ''}:${deps.project.value?.purpose ?? ''}`,
    () => {
      if (workIsThePersons || answers.value.work === workOfProject()) {
        return
      }
      if (advice.value || loading.value) {
        void load()
      } else {
        followPurpose()
      }
    },
  )

  return {
    answers,
    advice,
    loading,
    error,
    asking,
    askError,
    saving,
    applyError,
    hasTeam,
    sameAsNow,
    canApply,
    canUndo,
    askedModel,
    levelWithTeam,
    nameOf,
    load,
    answer,
    apply,
    undo,
    ask,
  }
}
