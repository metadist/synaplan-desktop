import type { ComputedRef, Ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import type { ActivityPhase } from '@/components/ChatActivity.vue'
import { useConfigStore } from '@/stores/config'
import { useErrorText } from '@/composables/useErrorText'
import type { RetryAttempt, UiMessage } from '@/composables/useChatActivity'
import { artifactFromPath, fileName } from '@/lib/artifactKind'
import { SITE_CARD, siteTurnFor } from '@/lib/turnRouting'
import { applyStepEvent, closeSteps, type TurnEnd } from '@/lib/turnSteps'
import { useUiStore } from '@/stores/ui'

/** Guards one in-flight turn. A newer turn or a project switch bumps `turnSeq`. */
export interface TurnClock {
  turnSeq: number
  streamTurn: number
  pendingDocument: boolean
  currentAttempt: RetryAttempt | null
  /** When the running turn was sent, in milliseconds. */
  startedAt: number
  /** The person pressed Stop on the running turn. */
  stopRequested: boolean
}

export function createTurnClock(): TurnClock {
  return {
    turnSeq: 0,
    streamTurn: 0,
    pendingDocument: false,
    currentAttempt: null,
    startedAt: 0,
    stopRequested: false,
  }
}

/** How much of the model's thinking the window holds: the latest words. */
const THINKING_KEPT_CHARS = 2000

/**
 * What it takes for the next words to start a paragraph of their own: a blank
 * line. One line break at the end is not one — the two parts would still be
 * drawn as one paragraph.
 */
export function paragraphBreak(content: string): string {
  if (content.trim() === '') {
    return ''
  }
  if (/\n[ \t]*\n[ \t]*$/.test(content)) {
    return ''
  }
  return /\n[ \t]*$/.test(content) ? '\n' : '\n\n'
}

export interface StreamTurnDeps {
  messages: Ref<UiMessage[]>
  sending: Ref<boolean>
  activity: Ref<ActivityPhase | null>
  error: Ref<string>
  errorCode: Ref<string>
  retryAttempt: Ref<RetryAttempt | null>
  clock: TurnClock
  projectId: ComputedRef<string>
  chatModel: ComputedRef<string>
  threadAssistantId: Ref<number | null>
  webSearchOn: ComputedRef<boolean>
  /** Follows new text while the person is at the end; `force` goes there. */
  scrollToBottom: (force?: boolean) => Promise<void>
  persistThread: () => Promise<void>
  refreshKnowledge: () => void
  clearInput: () => void
}

/**
 * Starts every turn and owns the plain chat stream: tokens, pictures and
 * sounds, and saving a reply the person asked for as a document. The steps of
 * a turn — plain chat and skill turn alike — arrive here too; a skill turn's
 * text arrives through `useAgentTurn`.
 */
export function useStreamTurn(deps: StreamTurnDeps) {
  const { t } = useI18n()
  const config = useConfigStore()
  const ui = useUiStore()
  const errorText = useErrorText()

  function bumpTurn(): number {
    deps.clock.turnSeq += 1
    deps.clock.streamTurn = deps.clock.turnSeq
    return deps.clock.turnSeq
  }

  function noteFailure(code: string, message: string, attempt: RetryAttempt | null): void {
    deps.errorCode.value = code
    deps.error.value = message
    if (attempt) {
      deps.retryAttempt.value = attempt
    }
    if (code === 'unauthorized') {
      config.markRevoked()
      void config.refresh()
    }
  }

  function currentAssistant(): UiMessage {
    const last = deps.messages.value[deps.messages.value.length - 1]
    if (last && last.role === 'assistant') {
      return last
    }
    const created: UiMessage = {
      role: 'assistant',
      content: '',
      model: deps.chatModel.value,
      createdAt: new Date().toISOString(),
    }
    deps.messages.value.push(created)
    return created
  }

  function appendAssistantText(text: string): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq) {
      return
    }
    const msg = currentAssistant()
    msg.content += text
    void deps.scrollToBottom()
  }

  /**
   * The model ran out of room and the answer is cut off. The answer remembers
   * that; its receipt and the row under it say so and offer to continue.
   * Nothing is written into the answer itself, which goes back to the model
   * with the next question.
   */
  function applyTruncated(): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq || !deps.sending.value) {
      return
    }
    currentAssistant().outcome = 'cut'
  }

  /** One step of the running turn: into the list of the answer it belongs to. */
  function applyStep(event: api.TurnStepEvent): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq || !deps.sending.value) {
      return
    }
    const msg = currentAssistant()
    msg.steps = applyStepEvent(msg.steps ?? [], event, Date.now())
    // Each stretch of thinking shows its own words, not the ones before it.
    if (event.kind === 'think' && event.phase === 'start') {
      delete msg.thinking
    }
    // The model writes again after a step: a new paragraph, not a run-on sentence.
    if (event.kind === 'answer' && event.phase === 'start') {
      msg.content += paragraphBreak(msg.content)
    }
    if (event.phase === 'end' && event.artifact) {
      pushArtifact(msg, artifactFromPath(event.artifact))
    }
    void deps.scrollToBottom()
  }

  /** Words of the model's thinking: shown under the running step, kept nowhere. */
  function applyThinking(text: string): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq || !deps.sending.value) {
      return
    }
    const msg = currentAssistant()
    msg.thinking = `${msg.thinking ?? ''}${text}`.slice(-THINKING_KEPT_CHARS)
  }

  /**
   * The turn is over: no step stays running, and the answer knows how long it
   * took and whether it ran to its end. A turn the person stopped ends the way
   * a finished one does on the wire, so the click is what tells them apart.
   */
  function endSteps(ended: 'done' | 'failed'): void {
    const msg = deps.messages.value[deps.messages.value.length - 1]
    if (!msg || msg.role !== 'assistant' || !msg.steps?.length) {
      return
    }
    const end: TurnEnd = deps.clock.stopRequested ? 'stopped' : ended
    const now = Date.now()
    msg.steps = closeSteps(msg.steps, now, end)
    if (end !== 'done' && msg.outcome === undefined) {
      msg.outcome = end
    }
    if (msg.elapsedMs === undefined && deps.clock.startedAt > 0) {
      msg.elapsedMs = Math.max(0, now - deps.clock.startedAt)
    }
    delete msg.thinking
  }

  function pushArtifact(msg: UiMessage, artifact: api.ChatArtifact): void {
    if (!msg.artifacts) {
      msg.artifacts = []
    }
    if (!msg.artifacts.some((item) => item.path === artifact.path)) {
      msg.artifacts.push(artifact)
    }
  }

  /**
   * The website of the running turn: its card in the answer, and the browser
   * when the app says the site may open and the person did not turn that off.
   */
  function applySite(view: api.SiteView): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq || !deps.sending.value) {
      return
    }
    const path = view.index ?? view.folder
    pushArtifact(currentAssistant(), {
      path,
      name: view.title.trim() || fileName(view.folder),
      kind: SITE_CARD,
    })
    void deps.scrollToBottom()
    if (view.mayOpen && !ui.sitesStayClosed) {
      // The app locks and reads the files once more before it opens them. A
      // browser that does not start is no failure of the turn: the card opens
      // the site too.
      void api.openSite(path).catch(() => undefined)
    }
  }

  /** A reply that ends on a question is the assistant asking for details, not the document. */
  function asksBack(text: string): boolean {
    const lastLine =
      text
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line.length > 0)
        .pop() ?? ''
    return lastLine.endsWith('?')
  }

  async function saveReplyAsDocument(): Promise<void> {
    const project = deps.projectId.value
    const msg = deps.messages.value[deps.messages.value.length - 1]
    if (!project || !msg || msg.role !== 'assistant') {
      return
    }
    if (msg.artifacts && msg.artifacts.length > 0) {
      return
    }
    const text = msg.content.trim()
    if (text.length < 8 || asksBack(text)) {
      return
    }
    try {
      const artifact = await api.saveTextArtifact(project, text, text.slice(0, 48))
      pushArtifact(msg, artifact)
      void deps.persistThread()
      deps.refreshKnowledge()
    } catch (e) {
      if (!deps.error.value) {
        deps.error.value = errorText(e)
      }
    }
  }

  function finishTurn(): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq) {
      return
    }
    endSteps('done')
    deps.sending.value = false
    deps.activity.value = null
    // A history-save failure has no turn code and must stay visible.
    if (deps.errorCode.value) {
      deps.error.value = ''
      deps.errorCode.value = ''
      deps.retryAttempt.value = null
      deps.clock.currentAttempt = null
    }
    if (deps.clock.pendingDocument) {
      deps.clock.pendingDocument = false
      void saveReplyAsDocument()
    }
    void deps.persistThread()
    deps.refreshKnowledge()
  }

  function onStreamError(error: api.StreamError): void {
    if (deps.clock.streamTurn !== deps.clock.turnSeq) {
      return
    }
    endSteps('failed')
    deps.sending.value = false
    deps.activity.value = null
    noteFailure(error.code, errorText(error), deps.clock.currentAttempt)
    void deps.persistThread()
  }

  /**
   * Stop came before the question went out: nothing is sent, and the turn
   * ends here the way a stopped one does.
   */
  function endUnsent(): void {
    applyStep({ kind: 'ask', phase: 'start' })
    deps.clock.pendingDocument = false
    finishTurn()
  }

  /**
   * Whether a message is a website turn in this chat. A site is written, not
   * run: the chat view asks this before it asks for leave to run programs.
   */
  async function isSiteTurn(text: string): Promise<boolean> {
    // The chat as it is now: the answer is about this one, whatever is on
    // screen when the app has read the message.
    const chat = deps.messages.value
    let kind: api.RequestKind | null = null
    try {
      kind = await api.classifyGeneration(text)
    } catch {
      kind = null
    }
    return siteTurnFor({ kind, text, messages: chat }) !== null
  }

  async function dispatchSend(text: string, useAgent: boolean, allowExec: boolean): Promise<void> {
    const turn = bumpTurn()
    const sendProject = deps.projectId.value
    if (!sendProject) {
      return
    }
    deps.error.value = ''
    deps.errorCode.value = ''
    deps.retryAttempt.value = null
    deps.clock.currentAttempt = { text, useAgent, allowExec }
    deps.clock.pendingDocument = false
    deps.clock.startedAt = Date.now()
    deps.clock.stopRequested = false
    // The site this chat built, read before anything of this turn joins it.
    const earlier = deps.messages.value.slice()
    deps.messages.value.push({ role: 'user', content: text, createdAt: new Date().toISOString() })
    deps.clearInput()
    deps.sending.value = true
    // Name the wait right away; the media branch below refines it once the
    // classifier says the person asked for a picture, sound, or video.
    deps.activity.value = deps.webSearchOn.value ? 'web' : 'thinking'
    // The person just sent this: the view goes to it, wherever it was.
    void deps.scrollToBottom(true)
    // The user's message is on disk before the answer streams.
    await deps.persistThread()
    if (turn !== deps.clock.turnSeq || deps.projectId.value !== sendProject) {
      return
    }
    if (deps.clock.stopRequested) {
      endUnsent()
      return
    }

    let kind: api.RequestKind | null = null
    try {
      kind = await api.classifyGeneration(text)
    } catch {
      // A classifier hiccup must never eat the message: it is a plain chat turn.
      kind = null
    }
    if (turn !== deps.clock.turnSeq || deps.projectId.value !== sendProject) {
      return
    }
    // The app starts a turn by clearing the Stop of the one before. A Stop
    // that came while the question was saved and read must not be lost to that.
    if (deps.clock.stopRequested) {
      endUnsent()
      return
    }

    if (kind === 'image' || kind === 'audio' || kind === 'video') {
      deps.clock.streamTurn = turn
      deps.activity.value = kind
      try {
        const artifact = await api.generateAndAttach(sendProject, kind, text)
        if (turn !== deps.clock.turnSeq || deps.projectId.value !== sendProject) {
          return
        }
        const msg = currentAssistant()
        msg.content = t(`chat.generated.${artifact.kind}`)
        pushArtifact(msg, artifact)
        finishTurn()
      } catch (e) {
        if (turn !== deps.clock.turnSeq) {
          return
        }
        deps.sending.value = false
        deps.activity.value = null
        if (!deps.error.value) {
          const commandError = api.asCommandError(e)
          noteFailure(commandError.code, errorText(e), deps.clock.currentAttempt)
        }
        void deps.persistThread()
      }
      return
    }
    // Skills write real .docx/.xlsx/.pptx files themselves; only a plain chat
    // reply is kept as a text document.
    deps.clock.pendingDocument = kind === 'document' && !useAgent
    const site = siteTurnFor({ kind, text, messages: earlier })

    // An answer that never got a word (a turn that failed, or wrote only a
    // file) has nothing to say to the model again.
    const wire: api.ChatMessage[] = deps.messages.value
      .filter((message) => message.role === 'user' || message.content.trim() !== '')
      .map((message) => ({ role: message.role, content: message.content }))
    // The question is on its way: say so before the app does, so the first
    // step is on screen with the click.
    applyStep({ kind: 'ask', phase: 'start' })
    try {
      if (site) {
        await api.sendSiteChat(sendProject, wire, deps.threadAssistantId.value, site.site)
      } else if (useAgent) {
        await api.sendAgentChat(sendProject, wire, allowExec, deps.threadAssistantId.value)
      } else {
        await api.sendChat(sendProject, wire, deps.threadAssistantId.value)
      }
    } catch (e) {
      if (turn !== deps.clock.turnSeq) {
        return
      }
      endSteps('failed')
      deps.sending.value = false
      deps.activity.value = null
      deps.clock.pendingDocument = false
      if (!deps.error.value) {
        const commandError = api.asCommandError(e)
        noteFailure(commandError.code, errorText(e), deps.clock.currentAttempt)
      }
      // A send the app refused reports no failure of its own: this is the
      // only place that keeps the steps, the time and the outcome of the turn.
      void deps.persistThread()
      return
    }
    // From the click on Stop the app drops every event of the turn, its end
    // included. The call above still returns, and for that turn this is the end.
    if (turn === deps.clock.turnSeq && deps.sending.value && deps.clock.stopRequested) {
      deps.clock.pendingDocument = false
      finishTurn()
    }
  }

  function resend(): void {
    const attempt = deps.retryAttempt.value
    if (!attempt || deps.sending.value) {
      return
    }
    const last = deps.messages.value[deps.messages.value.length - 1]
    if (last?.role === 'assistant' && !last.content.trim()) {
      deps.messages.value.pop()
    }
    const user = deps.messages.value[deps.messages.value.length - 1]
    if (user?.role === 'user' && user.content === attempt.text) {
      deps.messages.value.pop()
    }
    void dispatchSend(attempt.text, attempt.useAgent, attempt.allowExec)
  }

  async function stop(): Promise<void> {
    if (deps.sending.value) {
      deps.clock.stopRequested = true
    }
    try {
      await api.cancelChat()
    } catch {
      // Ignore: the turn ends on its own shortly after.
    }
  }

  async function listen(): Promise<UnlistenFn[]> {
    return [
      await api.onChatToken((token) => appendAssistantText(token)),
      await api.onTurnStep((event) => applyStep(event)),
      await api.onTurnThinking((text) => applyThinking(text)),
      await api.onTurnSite((view) => applySite(view)),
      await api.onChatTruncated(() => applyTruncated()),
      await api.onChatDone(() => finishTurn()),
      await api.onChatError((error) => onStreamError(error)),
    ]
  }

  return {
    bumpTurn,
    currentAssistant,
    appendAssistantText,
    applyStep,
    pushArtifact,
    finishTurn,
    onStreamError,
    isSiteTurn,
    dispatchSend,
    resend,
    stop,
    listen,
  }
}
