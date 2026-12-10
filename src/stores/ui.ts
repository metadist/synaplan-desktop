import { defineStore } from 'pinia'
import { ref } from 'vue'
import * as api from '@/services/tauri'
import { detectLocale, i18n, supportedLanguages, type SupportedLanguage } from '@/i18n'

/**
 * Primary rail: the five project views, plus the per-project `project` config
 * screen that sits under them. Global (machine-level) screens — `computer`,
 * `doctor`, `skills`, `settings` — are reached from the sidebar footer, never
 * from the rail.
 */
export type View =
  | 'chat'
  | 'notes'
  | 'files'
  | 'agents'
  | 'models'
  | 'project'
  | 'computer'
  | 'doctor'
  | 'skills'
  | 'settings'

/** The five primary project views on the rail (Project config is separate). */
export const PROJECT_VIEWS: readonly View[] = ['chat', 'notes', 'files', 'agents', 'models']
/** Everything that is not tied to a single project lives in the footer. */
export const GLOBAL_VIEWS: readonly View[] = ['computer', 'doctor', 'skills', 'settings']

/**
 * Which section the app shell is showing, plus how the person likes the
 * window: interface language and which columns are folded to a rail. The
 * preferences are persisted by the Rust side and survive sign-out.
 */
export const useUiStore = defineStore('ui', () => {
  const view = ref<View>('chat')
  const sidebarCollapsed = ref(false)
  const historyCollapsed = ref(false)
  const closeHides = ref(false)
  /** A finished website waits for its card instead of opening in the browser. */
  const sitesStayClosed = ref(false)
  /** The picked interface language; null follows the system. */
  const language = ref<SupportedLanguage | null>(null)
  /** Starter prompt handed from Agents → Chat. Consumed once by Chat. */
  const pendingChat = ref<{ prompt: string; autoSend: boolean } | null>(null)

  /** Someone asked for help with the models: Models opens with it unfolded. */
  const parrotWanted = ref(false)

  function setView(next: View): void {
    view.value = next
  }

  function askParrot(): void {
    parrotWanted.value = true
    view.value = 'models'
  }

  /** Read the wish once; the Models screen then owns whether the help is open. */
  function takeParrotWish(): boolean {
    const wanted = parrotWanted.value
    parrotWanted.value = false
    return wanted
  }

  function queueChatPrompt(prompt: string, autoSend = false): void {
    pendingChat.value = { prompt, autoSend }
    view.value = 'chat'
  }

  function takePendingChat(): { prompt: string; autoSend: boolean } | null {
    const next = pendingChat.value
    pendingChat.value = null
    return next
  }

  function applyLanguage(): void {
    i18n.global.locale.value = language.value ?? detectLocale()
  }

  function apply(prefs: api.UiPrefs): void {
    sidebarCollapsed.value = prefs.sidebarCollapsed
    historyCollapsed.value = prefs.historyCollapsed
    closeHides.value = prefs.closeHides ?? false
    sitesStayClosed.value = prefs.sitesStayClosed ?? false
    language.value = (supportedLanguages as readonly string[]).includes(prefs.language ?? '')
      ? (prefs.language as SupportedLanguage)
      : null
    applyLanguage()
  }

  async function loadPrefs(): Promise<void> {
    try {
      apply(await api.getUiPrefs())
    } catch {
      // Defaults are fine; the window still works.
    }
  }

  async function save(): Promise<void> {
    try {
      await api.setUiPrefs({
        language: language.value,
        sidebarCollapsed: sidebarCollapsed.value,
        historyCollapsed: historyCollapsed.value,
        closeHides: closeHides.value,
        sitesStayClosed: sitesStayClosed.value,
      })
    } catch {
      // A preference that did not stick is not worth an error banner.
    }
  }

  function toggleSidebar(): void {
    sidebarCollapsed.value = !sidebarCollapsed.value
    void save()
  }

  async function setCloseHides(hide: boolean): Promise<void> {
    closeHides.value = hide
    await save()
  }

  async function setSitesStayClosed(closed: boolean): Promise<void> {
    sitesStayClosed.value = closed
    await save()
  }

  function setHistoryCollapsed(collapsed: boolean): void {
    if (historyCollapsed.value === collapsed) {
      return
    }
    historyCollapsed.value = collapsed
    void save()
  }

  async function setLanguage(next: SupportedLanguage | null): Promise<void> {
    language.value = next
    applyLanguage()
    await save()
  }

  return {
    view,
    sidebarCollapsed,
    historyCollapsed,
    closeHides,
    sitesStayClosed,
    language,
    pendingChat,
    setView,
    askParrot,
    takeParrotWish,
    queueChatPrompt,
    takePendingChat,
    loadPrefs,
    toggleSidebar,
    setHistoryCollapsed,
    setCloseHides,
    setSitesStayClosed,
    setLanguage,
  }
})
