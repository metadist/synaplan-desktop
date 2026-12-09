import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import * as api from '@/services/tauri'

/**
 * The local project list and the active project. Everything is persisted by
 * the Rust side; this store only mirrors the last answer so the switcher and
 * the views share one source of truth.
 */
export const useProjectsStore = defineStore('projects', () => {
  const projects = ref<api.Project[]>([])
  const activeId = ref('')
  const personalId = ref('')
  const loaded = ref(false)
  const loading = ref(false)
  let selectGen = 0
  /** Updates that carry a project's models and are still on their way. */
  const modelSaves = ref(0)
  /** Projects whose defaults were already requested this session (no re-fetch on every switch). */
  const defaultsTried = new Set<string>()

  const active = computed<api.Project | null>(
    () => projects.value.find((p) => p.id === activeId.value) ?? projects.value[0] ?? null,
  )

  function apply(state: api.ProjectsState): void {
    projects.value = state.projects
    activeId.value = state.activeId
    personalId.value = state.personalId
    loaded.value = true
  }

  function replace(project: api.Project): void {
    const idx = projects.value.findIndex((p) => p.id === project.id)
    if (idx === -1) {
      projects.value = [...projects.value, project]
    } else {
      projects.value = projects.value.map((p) => (p.id === project.id ? project : p))
    }
  }

  /** True when at least one of the slots the app actually uses is still empty. */
  function missingUsedSlot(project: api.Project): boolean {
    const m = project.models
    return m.chat === '' || m.voice === '' || m.embed === '' || m.docs === ''
  }

  /**
   * Make sure the project starts with the workspace's recommended models. Runs
   * at most once per project and session, only when a used slot is empty, and
   * never blocks the UI: when the workspace cannot be reached the project stays
   * as it is and the views offer the Models panel instead.
   */
  async function ensureDefaults(id: string = activeId.value): Promise<void> {
    const project = projects.value.find((p) => p.id === id)
    if (!project || defaultsTried.has(id) || !missingUsedSlot(project)) {
      return
    }
    defaultsTried.add(id)
    // The defaults are a save of the models like any other: a pick or a team
    // waits until they are in, so neither writes over the other.
    modelSaves.value += 1
    try {
      replace(await api.applyDefaultModels(id))
    } catch {
      // Offered, not forced: the chat and files panels explain what is missing.
    } finally {
      modelSaves.value -= 1
    }
  }

  async function load(): Promise<void> {
    loading.value = true
    try {
      apply(await api.listProjects())
    } finally {
      loading.value = false
    }
    void ensureDefaults()
  }

  async function select(id: string): Promise<void> {
    if (id === activeId.value) {
      return
    }
    const gen = ++selectGen
    const state = await api.setActiveProject(id)
    if (gen === selectGen) {
      apply(state)
      void ensureDefaults(id)
    }
  }

  /** Create and switch to a project. `copyModelsFrom` copies that project's eight slots. */
  async function create(
    name: string,
    dictationLanguage: string,
    copyModelsFrom: string | null,
    purpose: string | null = null,
  ): Promise<api.Project> {
    const project = await api.createProject(name, dictationLanguage, copyModelsFrom, purpose)
    apply(await api.setActiveProject(project.id))
    await ensureDefaults(project.id)
    return projects.value.find((p) => p.id === project.id) ?? project
  }

  /**
   * A save of a project's models is on its way: a pick, a team, or the
   * workspace's defaults for a new project. Such a save writes the whole set,
   * so two at once would each write over what the other one changed: whoever
   * is about to write the models waits for this to be false.
   */
  const savingModels = computed(() => modelSaves.value > 0)

  async function update(id: string, patch: api.ProjectPatch): Promise<api.Project> {
    const models = patch.models !== undefined
    if (models) {
      modelSaves.value += 1
    }
    try {
      const project = await api.updateProject(id, patch)
      replace(project)
      return project
    } finally {
      if (models) {
        modelSaves.value -= 1
      }
    }
  }

  async function remove(id: string, removeFiles: boolean): Promise<void> {
    apply(await api.deleteProject(id, removeFiles))
  }

  function reset(): void {
    projects.value = []
    activeId.value = ''
    personalId.value = ''
    loaded.value = false
    defaultsTried.clear()
  }

  return {
    projects,
    activeId,
    personalId,
    loaded,
    loading,
    active,
    savingModels,
    load,
    select,
    create,
    update,
    remove,
    ensureDefaults,
    reset,
  }
})
