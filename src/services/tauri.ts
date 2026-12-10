import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { classifyGenerationLocal } from '@/lib/classifyGeneration'
import { localDay } from '@/lib/localDay'
import type { StoredStep, TurnStepEvent } from '@/lib/turnSteps'

export type { StoredStep, TurnStepEvent }

/** The paired/unpaired status reported by the Rust side. */
export interface Status {
  paired: boolean
  apiBaseUrl: string | null
  /** Last server address, kept after disconnect so pairing can pre-fill it. */
  lastApiBaseUrl?: string | null
  /**
   * The address the browser was last sent to for "Connect this computer".
   * It differs from the server address where the web app and the API have
   * addresses of their own.
   */
  lastConnectUrl?: string | null
  deviceId: number | null
  /** Email of the account that created the pairing code, when the server sends it. */
  account?: string | null
  keyBackend: string
  keyIsPlaintext: boolean
}

/** The serialised error shape every command rejects with. */
export interface CommandError {
  code: string
  message: string
}

export interface ChatMessage {
  role: 'user' | 'assistant'
  content: string
}

export interface StreamError {
  code: string
  message: string
}

export function getStatus(): Promise<Status> {
  return invoke<Status>('get_status')
}

export function defaultDeviceName(): Promise<string> {
  return invoke<string>('default_device_name')
}

export function validateBaseUrl(url: string): Promise<string> {
  return invoke<string>('validate_base_url', { url })
}

export function pair(baseUrl: string, code: string, deviceName: string): Promise<Status> {
  return invoke<Status>('pair', { baseUrl, code, deviceName })
}

export function pairWithKey(baseUrl: string, key: string): Promise<Status> {
  return invoke<Status>('pair_with_key', { baseUrl, key })
}

/** The page the browser shows after the hand-over, in the window's language. */
export interface ConnectPages {
  title: string
  connected: string
  failed: string
}

export interface BrowserConnect {
  /** The address that was opened, to open again or to copy. */
  url: string
  /** False when this computer has nothing that opens a web address. */
  opened: boolean
}

/**
 * Open the connect page of `baseUrl` in the browser and wait for it to hand a
 * pairing code back to this computer. `nonce` is what this attempt is
 * recognised by (see `newConnectState`). The result arrives through
 * `onConnectDone` or `onConnectFailed`; the key itself stays on the Rust side.
 */
export function startBrowserConnect(
  baseUrl: string,
  deviceName: string,
  nonce: string,
  pages: ConnectPages,
): Promise<BrowserConnect> {
  return invoke<BrowserConnect>('start_browser_connect', { baseUrl, deviceName, nonce, pages })
}

/**
 * Stop waiting for the browser. With `nonce` only that attempt is stopped, so
 * an attempt this screen already gave up on cannot stop the one after it.
 * Answers with where things stand: a cancel can land just after the exchange
 * kept its key, and then the status says `paired`.
 */
export function cancelBrowserConnect(nonce?: string): Promise<Status> {
  return invoke<Status>('cancel_browser_connect', { nonce: nonce ?? null })
}

/** A connect result, with the attempt it belongs to. */
export interface ConnectDone {
  nonce: string
  status: Status
}

export interface ConnectFailed {
  nonce: string
  error: CommandError
}

export function onConnectDone(cb: (done: ConnectDone) => void): Promise<UnlistenFn> {
  return listen<ConnectDone>('connect://done', (event) => cb(event.payload))
}

/** The exchange was refused; the page in the browser can be used again. */
export function onConnectFailed(cb: (failed: ConnectFailed) => void): Promise<UnlistenFn> {
  return listen<ConnectFailed>('connect://failed', (event) => cb(event.payload))
}

export function signOut(): Promise<void> {
  return invoke<void>('sign_out')
}

/**
 * Stream one chat turn inside a project. The Rust side puts the project's Chat
 * model in the request and refuses with `chat_model_unset` when none is set —
 * the webview never picks a model per turn.
 */
export function sendChat(
  projectId: string,
  messages: ChatMessage[],
  assistantId: number | null = null,
): Promise<void> {
  return invoke<void>('send_chat', { projectId, messages, assistantId })
}

export function cancelChat(): Promise<void> {
  return invoke<void>('cancel_chat')
}

/** Open an http(s) URL in the user's default browser. */
export function openUrl(url: string): Promise<void> {
  return invoke<void>('open_url', { url })
}

/** Reveal a local folder/file in the OS file manager (file gets highlighted). */
export function revealPath(path: string): Promise<void> {
  return invoke<void>('reveal_path', { path })
}

/** Open a local file or folder with its default application. */
export function openPath(path: string): Promise<void> {
  return invoke<void>('open_path', { path })
}

/**
 * Native open-file dialog; the picked paths still go through the Rust side's
 * allowlist when they are used, so the picker only saves typing. Empty when
 * the user cancels.
 */
export async function pickFiles(title: string): Promise<string[]> {
  const picked = await openDialog({ title, multiple: true, directory: false })
  return picked ?? []
}

/** Native folder dialog; `null` when the user cancels. */
export async function pickFolder(title: string): Promise<string | null> {
  return openDialog({ title, multiple: false, directory: true })
}

/** Native single-file dialog limited to the given extensions; `null` on cancel. */
export async function pickFile(title: string, extensions: string[]): Promise<string | null> {
  return openDialog({
    title,
    multiple: false,
    directory: false,
    filters: [{ name: extensions.join(', '), extensions }],
  })
}

export interface FilesystemPolicy {
  read: string[]
  outbox: string
  deny: string[]
  maxFileBytes: number
}

export interface Skill {
  name: string
  description: string
  dir: string
  bundled: boolean
  enabled: boolean
  source: string
  license: string | null
  compatibilityWarning: boolean
  allowUnattended: boolean
  blocked: boolean
  blockedReason: string | null
  version: string | null
  url: string | null
  sha: string | null
  needsPython: boolean
  needsNode: boolean
  needsLibreoffice: boolean
  pythonImports: string[]
}

export interface InstallPreview {
  name: string
  description: string
  license: string | null
  files: string[]
  compatibilityWarning: boolean
  source: string
  needsPython: boolean
  needsNode: boolean
  needsLibreoffice: boolean
  pythonImports: string[]
  cachePath: string | null
}

export function getFilesystemPolicy(): Promise<FilesystemPolicy> {
  return invoke<FilesystemPolicy>('get_filesystem_policy')
}

export function addReadFolder(path: string): Promise<FilesystemPolicy> {
  return invoke<FilesystemPolicy>('add_read_folder', { path })
}

export function removeReadFolder(path: string): Promise<FilesystemPolicy> {
  return invoke<FilesystemPolicy>('remove_read_folder', { path })
}

export function listSkills(): Promise<Skill[]> {
  return invoke<Skill[]>('list_skills')
}

export function setSkillEnabled(name: string, enabled: boolean): Promise<Skill[]> {
  return invoke<Skill[]>('set_skill_enabled', { name, enabled })
}

export function setSkillUnattended(name: string, allow: boolean): Promise<Skill[]> {
  return invoke<Skill[]>('set_skill_unattended', { name, allow })
}

export function previewSkillFolder(folder: string): Promise<InstallPreview> {
  return invoke<InstallPreview>('preview_skill_folder', { folder })
}

export function previewSkillZip(zipPath: string): Promise<InstallPreview> {
  return invoke<InstallPreview>('preview_skill_zip', { zipPath })
}

export function previewSkillUrl(url: string): Promise<InstallPreview> {
  return invoke<InstallPreview>('preview_skill_url', { url })
}

export function installSkillFromFolder(folder: string): Promise<Skill[]> {
  return invoke<Skill[]>('install_skill_from_folder', { folder })
}

export function installSkillFromZip(zipPath: string): Promise<Skill[]> {
  return invoke<Skill[]>('install_skill_from_zip', { zipPath })
}

export function installSkillFromUrl(url: string, cachePath: string | null): Promise<Skill[]> {
  return invoke<Skill[]>('install_skill_from_url', { url, cachePath })
}

export function removeSkill(name: string): Promise<Skill[]> {
  return invoke<Skill[]>('remove_skill', { name })
}

export function skillsDir(): Promise<string> {
  return invoke<string>('skills_dir')
}

export interface Tool {
  id: string
  name: string
  found: boolean
  path: string | null
  version: string | null
  hint: string
  /** True when this is the Python shipped inside the app. */
  bundled: boolean
}

export function runDoctor(): Promise<Tool[]> {
  return invoke<Tool[]>('run_doctor')
}

export function onChatToken(cb: (token: string) => void): Promise<UnlistenFn> {
  return listen<string>('chat://token', (event) => cb(event.payload))
}

export function onChatDone(cb: () => void): Promise<UnlistenFn> {
  return listen<null>('chat://done', () => cb())
}

export function onChatTruncated(cb: () => void): Promise<UnlistenFn> {
  return listen<null>('chat://truncated', () => cb())
}

export function onChatError(cb: (error: StreamError) => void): Promise<UnlistenFn> {
  return listen<StreamError>('chat://error', (event) => cb(event.payload))
}

/** Has the user allowed this install to run installed skills? */
export function getExecutionConsent(): Promise<boolean> {
  return invoke<boolean>('get_execution_consent')
}

export function setExecutionConsent(): Promise<void> {
  return invoke<void>('set_execution_consent')
}

/** Run one agentic (skill-enabled) turn inside a project. Emits agent://* events. */
export function sendAgentChat(
  projectId: string,
  messages: ChatMessage[],
  allowExec: boolean,
  assistantId: number | null = null,
): Promise<void> {
  return invoke<void>('send_agent_chat', {
    projectId,
    messages,
    allowExec,
    assistantId,
    localDay: localDay(),
  })
}

/** One page of a website a turn built. `file` is relative to the site's folder. */
export interface SitePage {
  file: string
  title: string
}

/** A link in `page` to a file the site does not hold. */
export interface SiteBrokenLink {
  page: string
  target: string
}

/** Something in `file` that would load from outside the site's folder. */
export interface SiteRemoteUse {
  file: string
  found: string
}

/** A website in a project's out folder, as the app read it from disk. */
export interface SiteView {
  folder: string
  /** The app's one rule for opening a site. The window never works it out itself. */
  mayOpen: boolean
  /** The path of the first page, when the site has one. */
  index: string | null
  title: string
  pages: SitePage[]
  broken: SiteBrokenLink[]
  remote: SiteRemoteUse[]
  /**
   * The files that hold script. The app does not read what script does: the
   * card says that the site holds script, and it keeps no site shut.
   */
  script: string[]
  /**
   * The files that ask for script as a module. A browser loads no module from
   * a folder, so that script may not run: the card says so, and it keeps no
   * site shut.
   */
  modules: string[]
  /** Every page carries the app's lock against loading from outside. */
  sealed: boolean
}

/**
 * Run one turn that builds a website, or changes the one this chat built
 * (`site`: the path of its card). Emits what a skill turn emits and, when
 * pages were written, `turn://site` before the end.
 */
export function sendSiteChat(
  projectId: string,
  messages: ChatMessage[],
  assistantId: number | null = null,
  site: string | null = null,
): Promise<void> {
  return invoke<void>('send_site_chat', {
    projectId,
    messages,
    assistantId,
    localDay: localDay(),
    site,
  })
}

/** The site a path belongs to, as it is on disk now. Nothing is changed. */
export function readSite(path: string): Promise<SiteView> {
  return invoke<SiteView>('read_site', { path })
}

/** The first page with the site's own style sheets written in, for the small preview. */
export function readSitePreview(path: string): Promise<string> {
  return invoke<string>('read_site_preview', { path })
}

/**
 * Open a site in the browser. The app locks and reads the files once more;
 * the answer says whether it opened (`mayOpen`) and what is in the way.
 */
export function openSite(path: string): Promise<SiteView> {
  return invoke<SiteView>('open_site', { path })
}

/** The website of the running turn, checked, before the turn ends. */
export function onTurnSite(cb: (view: SiteView) => void): Promise<UnlistenFn> {
  return listen<SiteView>('turn://site', (event) => cb(event.payload))
}

/**
 * One step of the running turn, plain chat or skill turn: the question went
 * out, the model thinks, Synaplan searches, a file is written. The window
 * words it; the app sends the kind and what it is about.
 */
export function onTurnStep(cb: (event: TurnStepEvent) => void): Promise<UnlistenFn> {
  return listen<TurnStepEvent>('turn://step', (event) => cb(event.payload))
}

/** Words of the model's thinking while they arrive. Shown, never stored. */
export function onTurnThinking(cb: (text: string) => void): Promise<UnlistenFn> {
  return listen<string>('turn://thinking', (event) => cb(event.payload))
}

export function onAgentText(cb: (text: string) => void): Promise<UnlistenFn> {
  return listen<string>('agent://text', (event) => cb(event.payload))
}

export function onAgentDone(cb: () => void): Promise<UnlistenFn> {
  return listen<null>('agent://done', () => cb())
}

export function onAgentError(cb: (error: StreamError) => void): Promise<UnlistenFn> {
  return listen<StreamError>('agent://error', (event) => cb(event.payload))
}

export interface PollStatus {
  running: boolean
  lastCheckinUnix: number | null
  nextCallAt: number | null
  jobsWaiting: number
  lastError: string | null
  /** `unreachable`, `feature_disabled`, `unauthorized`, `server`, or `plaintext`. */
  lastErrorCode?: string | null
  plaintextBlocked: boolean
  recentJobs?: Array<{
    skill: string
    state: string
    detail: string
    atUnix: number
  }>
}

export function getPollStatus(): Promise<PollStatus> {
  return invoke<PollStatus>('get_poll_status')
}

export function getStudioTiles(): Promise<string[]> {
  return invoke<string[]>('get_studio_tiles')
}

export function setStudioTiles(tiles: string[]): Promise<string[]> {
  return invoke<string[]>('set_studio_tiles', { tiles })
}

/** How the person likes the window; kept on this computer, survives sign-out. */
export interface UiPrefs {
  /** Interface language, or null to follow the system. */
  language: string | null
  sidebarCollapsed: boolean
  historyCollapsed: boolean
  /** Closing the window hides it and leaves jobs running. */
  closeHides?: boolean
  /** A finished website is not opened in the browser; its card opens it. */
  sitesStayClosed?: boolean
}

export function getUiPrefs(): Promise<UiPrefs> {
  return invoke<UiPrefs>('get_ui_prefs')
}

export function setUiPrefs(prefs: UiPrefs): Promise<UiPrefs> {
  return invoke<UiPrefs>('set_ui_prefs', { prefs })
}

/** Where this install keeps things — platform-native paths, reveal only, never build on them. */
export interface StorageInfo {
  projectsDir: string
  outboxDir: string
  skillsDir: string
  configDir: string
}

export function getStorageInfo(): Promise<StorageInfo> {
  return invoke<StorageInfo>('get_storage_info')
}

/** The opt-in debug log: on/off and where the file lives (platform-native path). */
export interface DebugLogSettings {
  enabled: boolean
  path: string
}

export function getDebugLog(): Promise<DebugLogSettings> {
  return invoke<DebugLogSettings>('get_debug_log')
}

export function setDebugLog(enabled: boolean): Promise<DebugLogSettings> {
  return invoke<DebugLogSettings>('set_debug_log', { enabled })
}

export function getAutostart(): Promise<boolean> {
  return invoke<boolean>('get_autostart')
}

export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>('set_autostart', { enabled })
}

export function onPollStatus(cb: (status: PollStatus) => void): Promise<UnlistenFn> {
  return listen<PollStatus>('poll://status', (event) => cb(event.payload))
}

/** The poll loop deleted the key because the server rejected it. */
export function onPairingRevoked(cb: (status: Status) => void): Promise<UnlistenFn> {
  return listen<Status>('pairing://revoked', (event) => cb(event.payload))
}

export interface TrayCopy {
  connected: string
  notConnected: string
  lastCheckin: string
  noCheckin: string
  noJobs: string
  jobsWaiting: string
  quit: string
}

export function setTrayCopy(copy: TrayCopy): Promise<void> {
  return invoke('set_tray_copy', { copy })
}

export function hideMainWindow(): Promise<void> {
  return invoke('hide_main_window')
}

export function quitApp(): Promise<void> {
  return invoke('quit_app')
}

export function onCloseRequested(cb: () => void): Promise<UnlistenFn> {
  return listen('window://close-requested', () => cb())
}

// ---- Projects ---------------------------------------------------------------

/** The eight per-project model slots (UI ids; never the server capability names). */
export const MODEL_SLOTS = [
  'chat',
  'voice',
  'speak',
  'vision',
  'image',
  'video',
  'embed',
  'docs',
] as const
export type ModelSlot = (typeof MODEL_SLOTS)[number]

/** This project's models. Each value is a catalog key (`service:providerId:tag`) or ''. */
export interface ProjectModels {
  chat: string
  voice: string
  speak: string
  vision: string
  image: string
  video: string
  embed: string
  docs: string
  /** Set while `chat` still holds a pre-catalog bare provider id. */
  chatLegacyProviderId: string | null
  /** Empty means the Chat slot. */
  researchLead?: string
  /** Empty means the Documents slot. */
  researchReader?: string
  /** Empty means the recommended checker. */
  researchChecker?: string
}

export type ProjectKind = 'personal' | 'project'

export interface Project {
  id: string
  slug: string
  name: string
  kind: ProjectKind
  createdAt: string
  updatedAt: string
  dictationLanguage: string
  defaultAssistantId: number | null
  assistantIds: number[]
  enabledSkills: string[]
  models: ProjectModels
  /** Synaplan knowledge-folder group key, always `DESKTOP:{id}`. */
  knowledgeFolder: string
  /** This project's turns may search the live web through the workspace. */
  webSearch: boolean
  /** The thinking level the person set. `null`: the provider decides. */
  thinkingEffort?: string | null
  /** What the project is for (`study`, `legal`, `data`). `null`: it does not say. */
  purpose?: string | null
  /** Platform-native paths; display or reveal them, never build on them in JS. */
  projectDir: string
  notesDir: string
  outDir: string
}

export interface ProjectsState {
  projects: Project[]
  activeId: string
  personalId: string
}

/** Partial update. Omit a key to leave it alone; `defaultAssistantId: null` clears it. */
export interface ProjectPatch {
  name?: string
  dictationLanguage?: string
  defaultAssistantId?: number | null
  assistantIds?: number[]
  enabledSkills?: string[]
  models?: ProjectModels
  webSearch?: boolean
  /** A level name sets it; `''` hands the choice back to the provider. */
  thinkingEffort?: string
  /** One of the purposes sets it; `''` takes it back. */
  purpose?: string
}

export function listProjects(): Promise<ProjectsState> {
  return invoke<ProjectsState>('list_projects')
}

export function getProject(id: string): Promise<Project> {
  return invoke<Project>('get_project', { id })
}

export function getActiveProject(): Promise<Project> {
  return invoke<Project>('get_active_project')
}

export function createProject(
  name: string,
  dictationLanguage: string,
  copyModelsFrom: string | null,
  purpose: string | null = null,
): Promise<Project> {
  return invoke<Project>('create_project', { name, dictationLanguage, copyModelsFrom, purpose })
}

export function updateProject(id: string, patch: ProjectPatch): Promise<Project> {
  return invoke<Project>('update_project', { id, patch })
}

export function deleteProject(id: string, removeFiles: boolean): Promise<ProjectsState> {
  return invoke<ProjectsState>('delete_project', { id, removeFiles })
}

export function setActiveProject(id: string): Promise<ProjectsState> {
  return invoke<ProjectsState>('set_active_project', { id })
}

// ---- Model catalog ----------------------------------------------------------

/** One selectable model as the workspace advertises it. */
export interface CatalogEntry {
  /** Catalog key `service:providerId:tag`; a bare provider id only in the flat-list fallback. */
  id: string
  providerId: string
  service: string
  name: string
  available: boolean
  unavailableReason: string | null
  // What the workspace publishes about the model. Each one is absent when the
  // workspace does not say it; the app then says "not published" and never
  // fills in a figure of its own.
  /** One line in English. */
  description?: string
  /** 0 to 10. */
  quality?: number
  /** `false`: the workspace knows of no published price. */
  priceKnown?: boolean
  /** USD per the unit beside it. */
  priceIn?: number
  priceOut?: number
  /** `per1M` is one million tokens; the app shows a price for that unit only. */
  priceInUnit?: string
  priceOutUnit?: string
  /** ISO 3166-1 alpha-2 in upper case, or `EU`: where the data is processed. */
  country?: string
  /** The model runs on the operator's own machines. */
  local?: boolean
  /** Feature names of the catalog, lower case (`reasoning`, `vision`, …). */
  features?: string[]
  /** Tokens in and out together. */
  contextWindow?: number
  /** Thinking levels this model takes, cheapest first. */
  effortLevels?: string[]
  /** The level a turn runs at when it names none, where the workspace picks one. */
  effortDefault?: string
}

/** Where a slot's entries came from. */
export type SlotSource = 'catalog' | 'audio_models' | 'flat_models' | 'none'

export interface ModelCatalog {
  slots: Record<ModelSlot, CatalogEntry[]>
  sources: Record<ModelSlot, SlotSource>
  /** The workspace does not offer the model catalog yet. */
  catalogMissing: boolean
}

export interface ModelCatalogResult {
  catalog: ModelCatalog
  /** The project's pre-catalog Chat pick was upgraded and saved; reload the project. */
  rebound: boolean
}

export function getModelCatalog(projectId: string): Promise<ModelCatalogResult> {
  return invoke<ModelCatalogResult>('get_model_catalog', { projectId })
}

/** How fast a model answered on this computer, from its last counted answers. */
export interface SpeedFigures {
  /** Mean time from the send to the first word, in milliseconds. */
  firstWordMs: number
  wordsPerSecond: number
  /** How many answers the two figures rest on (at most 20). */
  turns: number
}

/** Measured speed by catalog key. A model without a counted answer is absent. */
export function getModelSpeed(): Promise<Record<string, SpeedFigures>> {
  return invoke<Record<string, SpeedFigures>>('get_model_speed')
}

// ---- The model consultant ---------------------------------------------------

/**
 * What the person told the consultant. An answer left out means its first
 * choice: everyday work, anywhere, best answers. The choices are listed for
 * the window in `useParrot.ts`, and a test holds both against the app's.
 */
export interface ParrotAnswers {
  work?: 'everyday' | 'study' | 'legal' | 'data'
  place?: 'anywhere' | 'europe' | 'own'
  priority?: 'best' | 'fast' | 'cheap'
}

/** Why a model is in the team. The window words each one. */
export type ParrotReason =
  | 'best_quality'
  | 'fast_here'
  | 'low_cost'
  | 'in_europe'
  | 'own_machines'
  | 'thinks'
  | 'reads_images'
  | 'workspace_default'
  | 'only_choice'

export interface ParrotPick {
  slot: ModelSlot
  /** The catalog key of the model. */
  id: string
  reasons: ParrotReason[]
}

export interface ParrotAdvice {
  picks: ParrotPick[]
  /** The thinking level that suits the work, when the Chat pick takes it. */
  effort: string | null
  /** Uses the workspace has models for, none of which fits the answers. */
  unfilled: ModelSlot[]
  /** Models left out because the workspace publishes no location for them. */
  withoutPlace: number
  /** Free text, only after a typed question. */
  reply: string | null
  /** The name of the model that wrote `reply`. */
  answeredBy: string | null
}

/**
 * The team on screen when a question is typed: use to model, and the level.
 * After an earlier answer it can differ from what the rules give.
 */
export interface ParrotShown {
  picks: Partial<Record<ModelSlot, string>>
  /** The level on screen; `''` for a team that is shown without one. */
  effort: string
}

/** The team the rules give for these answers. No model is asked, nothing is changed. */
export function parrotAdvise(answers: ParrotAnswers): Promise<ParrotAdvice> {
  return invoke<ParrotAdvice>('parrot_advise', { answers })
}

/**
 * One typed question about the choice. It is about the team on screen, and
 * the Chat pick of that team answers it; it is sent the question, the answers
 * and the model list, and nothing of a project. The team comes back as the
 * answer leaves it. Nothing is changed.
 */
export function parrotAsk(
  answers: ParrotAnswers,
  question: string,
  language: string,
  team: ParrotShown,
): Promise<ParrotAdvice> {
  return invoke<ParrotAdvice>('parrot_ask', { answers, question, language, team })
}

/**
 * Fill the project's unset model slots with the workspace's recommended models
 * so a fresh project works without a setup step. Picks already made are kept.
 * Returns the project as it is now.
 */
export function applyDefaultModels(projectId: string): Promise<Project> {
  return invoke<Project>('apply_default_models', { projectId })
}

// ---- Assistants (recipes on the workspace) ----------------------------------

/** Catalog keys a published recipe names; `null` means "workspace default". */
export interface AssistantModels {
  chat: string | null
  vision: string | null
  vectorize: string | null
}

/** Reader view of an Assistant. `models` is absent until the workspace sends it. */
export interface Assistant {
  id: number
  name: string
  description: string | null
  icon: string | null
  status: string | null
  models: AssistantModels | null
}

/**
 * The Assistants this key may run. Rejects with `assistants_disabled` when the
 * workspace has them turned off — that is a state to name, not an empty list.
 */
export function listAssistants(): Promise<Assistant[]> {
  return invoke<Assistant[]>('list_assistants')
}

// ---- Dictation (audio bytes go to Rust; the key never comes back) ------------

export interface DictationSession {
  sessionId: string
}

/**
 * Open a live dictation session with the project's Dictation model and
 * language. Rejects with `voice_model_unset` when the project has none —
 * the caller must not open the microphone then.
 */
export function dictationStart(projectId: string, prompt: string): Promise<DictationSession> {
  return invoke<DictationSession>('dictation_start', { projectId, prompt })
}

/** Append 16 kHz mono 16-bit PCM; `commit` marks the end of a phrase. */
export function dictationChunk(sessionId: string, pcm: Uint8Array, commit: boolean): Promise<void> {
  return invoke<void>('dictation_chunk', { sessionId, pcm: Array.from(pcm), commit })
}

/** The text recognised so far in a live session. */
export function dictationPoll(sessionId: string): Promise<string> {
  return invoke<string>('dictation_poll', { sessionId })
}

/** Transcribe what is still pending and return the whole live text. */
export function dictationCommit(sessionId: string): Promise<string> {
  return invoke<string>('dictation_commit', { sessionId })
}

export function dictationClose(sessionId: string): Promise<void> {
  return invoke<void>('dictation_close', { sessionId })
}

/** One-shot transcription of a whole take (e.g. `audio/webm`). */
export function dictationTranscribe(
  projectId: string,
  prompt: string,
  audio: Uint8Array,
  mime: string,
): Promise<string> {
  return invoke<string>('dictation_transcribe', {
    projectId,
    prompt,
    audio: Array.from(audio),
    mime,
  })
}

// ---- Out folder (what skills produced for the project) -----------------------

export interface OutFile {
  name: string
  size: number
  modifiedAt: string
  /** Platform-native path, for "Show in folder" only. */
  path: string
}

/** Files in the project's `out/` folder, newest first. */
export function listOutFiles(projectId: string): Promise<OutFile[]> {
  return invoke<OutFile[]>('list_out_files', { projectId })
}

// ---- Knowledge folder (files sent to Synaplan) ------------------------------

/** Plain-language lifecycle of a file in the project's knowledge folder. */
export type KnowledgeState = 'sent' | 'reading' | 'indexing' | 'ready' | 'stale' | 'failed'

export interface KnowledgeFile {
  id: number
  name: string
  size: number
  state: KnowledgeState
  /** Plain reason when `state` is `failed`, if the workspace gave one. */
  detail: string | null
  uploadedAt: string
  /** Original path on this computer, if this install sent the file. */
  sourcePath?: string | null
  sourceDir?: string | null
  sourceAvailable?: boolean
}

export function listProjectFiles(projectId: string): Promise<KnowledgeFile[]> {
  return invoke<KnowledgeFile[]>('list_project_files', { projectId })
}

/**
 * Send a local file (a path the OS handed us) into the project's knowledge
 * folder. Rust reads the file, checks it lies in an allowed folder and attaches
 * the project's index/documents models; the key never enters JS.
 */
export function uploadProjectFile(projectId: string, path: string): Promise<KnowledgeFile> {
  return invoke<KnowledgeFile>('upload_project_file', { projectId, path })
}

export function deleteProjectFile(projectId: string, fileId: number): Promise<void> {
  return invoke<void>('delete_project_file', { projectId, fileId })
}

export type GenerationKind = 'image' | 'audio' | 'video' | 'document'
/**
 * What a message asks the project to make: a file of one kind, a website
 * (`site`), or a change to the website it speaks of as being there
 * (`site_change`: "make the website blue").
 */
export type RequestKind = GenerationKind | 'site' | 'site_change'

export interface ChatArtifact {
  path: string
  name: string
  kind: string
  fileId?: number | null
}

/** HTML from a project's out folder, for the offline page preview. */
export function readOutHtml(path: string): Promise<string> {
  return invoke<string>('read_out_html', { path })
}

/** Webview URL for a file this app wrote (project out folder). */
export function localFileUrl(path: string): string {
  try {
    return convertFileSrc(path)
  } catch {
    return ''
  }
}

export async function classifyGeneration(text: string): Promise<RequestKind | null> {
  try {
    return await invoke<RequestKind | null>('classify_generation', { text })
  } catch {
    // Stale desktop binary: still route create-requests instead of chatting.
    return classifyGenerationLocal(text)
  }
}

export function generateAndAttach(
  projectId: string,
  kind: GenerationKind,
  prompt: string,
): Promise<ChatArtifact> {
  return invoke<ChatArtifact>('generate_and_attach', { projectId, kind, prompt })
}

export function saveTextArtifact(
  projectId: string,
  content: string,
  name: string,
): Promise<ChatArtifact> {
  return invoke<ChatArtifact>('save_text_artifact', { projectId, content, name })
}

export function attachLocalArtifact(projectId: string, path: string): Promise<ChatArtifact> {
  return invoke<ChatArtifact>('attach_local_artifact', { projectId, path })
}

/** OS drag-and-drop over the app window, as Tauri reports it. */
export type FileDropEvent =
  | { type: 'enter'; paths: string[] }
  | { type: 'over' }
  | { type: 'drop'; paths: string[] }
  | { type: 'leave' }

export function onFileDrop(cb: (event: FileDropEvent) => void): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((event) => cb(event.payload))
}

// ---- Notes ------------------------------------------------------------------

/** A Markdown note on this computer, addressed by its file name only. */
export interface NoteSummary {
  name: string
  title: string
  updatedAt: string
  size: number
}

export interface Note extends Omit<NoteSummary, 'size'> {
  content: string
  /** Platform-native path — reveal it, never build on it in JS. */
  path: string
}

export function listNotes(projectId: string, query = ''): Promise<NoteSummary[]> {
  return invoke<NoteSummary[]>('list_notes', { projectId, query })
}

export function createNote(projectId: string): Promise<Note> {
  return invoke<Note>('create_note', { projectId })
}

export function readNote(projectId: string, name: string): Promise<Note> {
  return invoke<Note>('read_note', { projectId, name })
}

export function writeNote(projectId: string, name: string, content: string): Promise<NoteSummary> {
  return invoke<NoteSummary>('write_note', { projectId, name, content })
}

export function deleteNote(projectId: string, name: string): Promise<void> {
  return invoke<void>('delete_note', { projectId, name })
}

// ---- Chats (per project) ----------------------------------------------------

export interface StoredChatMessage {
  role: 'user' | 'assistant'
  content: string
  /** Chat model in force for an assistant reply; '' for user messages. */
  model: string
  createdAt: string
  artifacts?: ChatArtifact[]
  /** What the turn did to produce this answer, as it ended. */
  steps?: StoredStep[]
  /** The whole turn in milliseconds. */
  elapsedMs?: number | null
  /** `failed` or `stopped` when the turn did not run to its end. */
  outcome?: string | null
}

export interface ChatThread {
  id: string
  projectId: string
  title: string
  createdAt: string
  updatedAt: string
  assistantId: number | null
  messages: StoredChatMessage[]
  research?: ResearchThreadRef | null
}

export interface ResearchThreadRef {
  runId: string
  startedAt: string
  status: string
  reportPath: string
  version: number
}

export interface ChatSummary {
  id: string
  projectId: string
  title: string
  createdAt: string
  updatedAt: string
  messageCount: number
  assistantId: number | null
}

export function listChats(projectId: string): Promise<ChatSummary[]> {
  return invoke<ChatSummary[]>('list_chats', { projectId })
}

/** A fresh, unsaved thread with a Rust-minted id. */
export function newChat(projectId: string): Promise<ChatThread> {
  return invoke<ChatThread>('new_chat', { projectId })
}

export function loadChat(projectId: string, chatId: string): Promise<ChatThread> {
  return invoke<ChatThread>('load_chat', { projectId, chatId })
}

export function saveChat(thread: ChatThread): Promise<void> {
  return invoke<void>('save_chat', { thread })
}

export function deleteChat(projectId: string, chatId: string): Promise<void> {
  return invoke<void>('delete_chat', { projectId, chatId })
}

export interface ResearchCapabilities {
  enabled: boolean
  researchProtocol: number
  depths: string[]
  webSearchAvailable: boolean
  webSearchProvider: { id: string; self_hosted: boolean; country: string | null } | null
  knowledgeAvailable: boolean
  readDocuments: boolean
  strictWorld: boolean
  maxActiveThorough: number
  limits: { standardPerDay: number | null; thoroughPerDay: number | null }
}

export interface ResearchRunRef {
  id: string
  status: string
  researchProtocol: number
}

export interface ResearchEventPayload {
  runId: string
  seq: number | null
  name: string
  data: Record<string, unknown>
}

export function researchCapabilities(): Promise<ResearchCapabilities | null> {
  return invoke('research_capabilities')
}

export function researchStart(input: {
  projectId: string
  question: string
  depth: string
  web: boolean
  useFiles: boolean
  idempotencyKey: string
}): Promise<ResearchRunRef> {
  return invoke('research_start', input)
}

export function researchAttach(runId: string): Promise<void> {
  return invoke('research_attach', { runId })
}

export function researchState(runId: string): Promise<Record<string, unknown>> {
  return invoke('research_state', { runId })
}

export function researchInput(
  runId: string,
  input: Record<string, unknown>,
): Promise<Record<string, unknown>> {
  return invoke('research_input', { runId, input })
}

export function researchCancel(runId: string): Promise<Record<string, unknown>> {
  return invoke('research_cancel', { runId })
}

export function researchFollowUp(
  runId: string,
  kind: string,
  text: string | null,
  idempotencyKey: string,
): Promise<ResearchRunRef> {
  return invoke('research_follow_up', { runId, kind, text, idempotencyKey })
}

export function researchListActive(): Promise<ResearchRunRef[]> {
  return invoke('research_list_active')
}

export function researchDelete(runId: string): Promise<void> {
  return invoke('research_delete', { runId })
}

export function researchSaveReport(input: {
  projectId: string
  question: string
  version: number
  markdown: string
  sourcesJson: string
}): Promise<{ path: string; sourcesPath: string; version: number }> {
  return invoke('research_save_report', input)
}

export function researchListVersions(projectId: string, question: string): Promise<number[]> {
  return invoke('research_list_versions', { projectId, question })
}

export function researchRestoreVersion(
  projectId: string,
  question: string,
  version: number,
): Promise<{ path: string; markdown: string; version: number }> {
  return invoke('research_restore_version', { projectId, question, version })
}

export interface FolderWalkFile {
  path: string
  name: string
  kind: string
  bytes: number
}

export interface FolderWalk {
  root: string
  files: FolderWalkFile[]
  skipped: { name: string; reason: string }[]
  pdf: number
  word: number
  excel: number
  other: number
  totalBytes: number
  /** More files were in the folder than one add lists. */
  truncated: boolean
}

export function researchWalkFolder(path: string, subfolders: boolean): Promise<FolderWalk> {
  return invoke('research_walk_folder', { path, subfolders })
}

export function researchNotify(sentence: string, projectId: string, chatId: string): Promise<void> {
  return invoke('research_notify', { sentence, projectId, chatId })
}

export function researchTakeOpen(): Promise<{
  projectId: string
  chatId: string
  sentence: string
} | null> {
  return invoke('research_take_open')
}

export function researchSetTray(text: string): Promise<void> {
  return invoke('research_set_tray', { text })
}

export function onResearchEvent(cb: (event: ResearchEventPayload) => void): Promise<UnlistenFn> {
  return listen<ResearchEventPayload>('research://event', (event) => cb(event.payload))
}

/** Narrow an unknown thrown value into a {@link CommandError}. */
export function asCommandError(err: unknown): CommandError {
  if (err && typeof err === 'object' && 'code' in err && 'message' in err) {
    return err as CommandError
  }
  return { code: 'unexpected', message: String(err) }
}
