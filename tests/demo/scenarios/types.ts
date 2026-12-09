/**
 * The JSON contract between a recorded demo and `fake-tauri.js`. Everything is
 * plain data so it can be handed to the page with `addInitScript`; the fake
 * side reads it as `window.__SYNAPLAN_DEMO__`.
 */

export type DemoLanguage = 'de' | 'en'

export interface DemoModels {
  chat: string
  voice: string
  speak: string
  vision: string
  image: string
  video: string
  embed: string
  docs: string
  chatLegacyProviderId: null
}

/** One model of the workspace's list, with the facts it publishes (all optional). */
export interface DemoCatalogEntry {
  id: string
  providerId: string
  service: string
  name: string
  available: boolean
  unavailableReason: string | null
  description?: string
  quality?: number
  priceKnown?: boolean
  priceIn?: number
  priceOut?: number
  priceInUnit?: string
  priceOutUnit?: string
  country?: string
  local?: boolean
  features?: string[]
  contextWindow?: number
  effortLevels?: string[]
  effortDefault?: string
}

export type DemoSlot = Exclude<keyof DemoModels, 'chatLegacyProviderId'>

export interface DemoProject {
  id: string
  slug: string
  name: string
  kind: 'personal' | 'project'
  enabledSkills: string[]
  webSearch: boolean
  /** The thinking level the person set; absent means the provider decides. */
  thinkingEffort?: string
  /** What the project is for (`study`, `legal`, `data`); absent means it does not say. */
  purpose?: string
  models: DemoModels
  /** Platform-native paths, shown or revealed only. */
  projectDir: string
  notesDir: string
  outDir: string
}

export interface DemoNote {
  name: string
  title: string
  content: string
  updatedAt?: string
}

export interface DemoFile {
  name: string
  size: number
  path?: string
}

/** A path the native file dialog "returns" when the person clicks Add files. */
export interface DemoPick {
  path: string
  size: number
}

/**
 * One step of a turn, optionally with a file it produced. `tool` is the kind
 * the app sends in `turn://step`; the window words it. `start` and `end` are
 * notes for the reader of the scenario. What the step is about (`detail`) is
 * read from `start` when it is not given: the file or program after the verb.
 */
export interface StepEvent {
  kind: 'step'
  tool:
    | 'think'
    | 'web_search'
    | 'web_fetch'
    | 'knowledge_search'
    | 'read_document'
    | 'list_files'
    | 'read_file'
    | 'write_file'
    | 'run_program'
    | 'check_site'
    | 'tool'
  start: string
  end: string
  /** Search words, a host, a file name, a program name. */
  detail?: string
  /** Words of the model's thinking, sent while a `think` step runs. */
  thinking?: string
  ok?: boolean
  artifact?: string
  size?: number
  /** How long the step "runs" before it ends. */
  ms: number
}

export interface TextEvent {
  kind: 'text'
  text: string
  wordMs?: number
}

export interface PauseEvent {
  kind: 'pause'
  ms: number
}

/** The model ran out of room: the answer so far is all there is. Chat turns only. */
export interface CutEvent {
  kind: 'cut'
}

export type TurnEvent = StepEvent | TextEvent | PauseEvent | CutEvent

/**
 * A website as the app would report it after its check. The check itself is
 * the app's and is tested there; a scenario states its result. The site may
 * open when it has an `index.html` and nothing is listed as in the way.
 */
export interface DemoSite {
  folder: string
  title: string
  pages: Array<{ file: string; title: string }>
  broken?: Array<{ page: string; target: string }>
  remote?: Array<{ file: string; found: string }>
  /** The files that hold script, which a site opens without. */
  script?: string[]
  /** The first page, as the small preview in the chat gets it. */
  preview?: string
}

export interface TurnScript {
  /** Delay before the first event, the model "thinking". */
  thinkMs?: number
  events: TurnEvent[]
  /** A website turn: it ends with this site, checked, before the turn is done. */
  site?: DemoSite
  /** End the turn with this error after its events, the way a failed turn ends. */
  fail?: { code: string; message: string }
}

export interface DoctorTool {
  id: string
  name: string
  found: boolean
  path: string | null
  version: string | null
  hint: string
}

/** One team the consultant recommends, as the app's rules would give it. */
export interface DemoParrotTeam {
  /** The answers this team is for; a key left out fits every answer. */
  when?: Partial<Record<'work' | 'place' | 'priority', string>>
  advice: {
    picks: Array<{ slot: DemoSlot; id: string; reasons: string[] }>
    effort?: string | null
    unfilled?: DemoSlot[]
    withoutPlace?: number
  }
}

/**
 * The consultant, scripted. The rules that choose a team are the app's and are
 * tested there; a scenario states their result for the answers it walks.
 */
export interface DemoParrot {
  /** The first team whose `when` matches is given. */
  teams: DemoParrotTeam[]
  /** What the Chat model of the team answers to a typed question. Absent: it times out. */
  reply?: string
  replyMs?: number
  /** Picks the answer changes: each one replaces the team's pick for its use. */
  replyPicks?: DemoParrotTeam['advice']['picks']
}

export interface DemoScenario {
  id: string
  language: DemoLanguage
  apiBaseUrl: string
  deviceName?: string
  keyBackend?: string
  lastCheckinUnix?: number
  paths: {
    sep: '/' | '\\'
    projectsDir: string
    outboxDir: string
    skillsDir: string
    configDir: string
  }
  personal: DemoProject
  project: DemoProject
  /** Skills enabled on this computer (the project narrows them with enabledSkills). */
  skills: string[]
  defaultModels?: Partial<Omit<DemoModels, 'chatLegacyProviderId'>>
  /** The workspace's model list. Absent: the workspace has sent no list yet. */
  catalog?: Partial<Record<DemoSlot, DemoCatalogEntry[]>>
  /** Speed measured on "this computer", by catalog key. */
  modelSpeed?: Record<string, { firstWordMs: number; wordsPerSecond: number; turns: number }>
  /** What the model consultant says. Absent: it finds no team. */
  parrot?: DemoParrot
  executionConsent: boolean
  studioTiles?: string[]
  assistants?: unknown[]
  notes?: DemoNote[]
  files?: DemoFile[]
  pickFiles?: DemoPick[]
  pickFolder?: string | null
  uploadMs?: number
  wordMs?: number
  doctor?: DoctorTool[]
  /** Consumed in order: the n-th send gets the n-th script. */
  turns: TurnScript[]
}

/** What the spec drives, step by step; also the storyboard the docs describe. */
export interface DemoStoryboard {
  scenario: DemoScenario
  /** The caption shown at the bottom of the recording before the first action. */
  title: string
  /** Each act is one thing the person does, with the caption shown while it happens. */
  acts: DemoAct[]
}

export type DemoAct =
  | { kind: 'caption'; text: string; holdMs?: number }
  | { kind: 'openPanel'; tab: 'notes' | 'files'; caption: string; holdMs?: number }
  | { kind: 'openNote'; name: string; caption: string; holdMs?: number }
  | { kind: 'closePanel' }
  | { kind: 'addFiles'; caption: string; waitReadyMs?: number }
  | { kind: 'send'; prompt: string; caption: string; consent?: boolean }
  | { kind: 'reveal'; artifactIndex: number; caption: string }
  | { kind: 'wait'; ms: number }
