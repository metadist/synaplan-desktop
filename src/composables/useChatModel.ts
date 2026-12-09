import { computed, onActivated } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProjectsStore } from '@/stores/projects'
import { useModelCatalog } from '@/composables/useModelCatalog'
import { countryName, effortLevelsOf, placeOf } from '@/lib/modelFacts'

/**
 * What the chat screen says about the active project's Chat model: where it
 * runs, and the thinking levels it takes. Both come from the workspace's
 * catalog; while that is not loaded, or does not say, they stay empty and the
 * screen shows neither.
 */
export function useChatModel(onError: (failure: unknown) => void) {
  const { t, locale } = useI18n()
  const projects = useProjectsStore()
  const projectId = computed(() => projects.active?.id ?? '')
  const catalog = useModelCatalog(projectId)

  // The chat screen is kept alive. A list that could not be read, say while
  // the workspace was out of reach, is asked for again when the person
  // comes back to the chat.
  onActivated(() => {
    if (catalog.error.value && !catalog.loading.value) {
      void catalog.load()
    }
  })

  const entry = computed(() => {
    const key = projects.active?.models.chat ?? ''
    return key === '' ? null : (catalog.entries('chat').find((e) => e.id === key) ?? null)
  })

  /** "Germany", "Your workspace's own machines", or '' when not published. */
  const place = computed(() => {
    const where = entry.value ? placeOf(entry.value) : null
    if (!where) {
      return ''
    }
    if (where.local) {
      return t('chat.modelOwnMachines')
    }
    return where.country ? countryName(where.country, locale.value) : ''
  })

  const levels = computed(() => effortLevelsOf(entry.value))
  const standardLevel = computed(() => entry.value?.effortDefault ?? '')
  const level = computed(() => projects.active?.thinkingEffort ?? '')

  /** Set the project's level; '' hands the choice back. */
  async function setLevel(next: string): Promise<void> {
    const id = projectId.value
    if (id === '') {
      return
    }
    try {
      await projects.update(id, { thinkingEffort: next })
    } catch (failure) {
      onError(failure)
    }
  }

  return { entry, place, levels, standardLevel, level, setLevel }
}
