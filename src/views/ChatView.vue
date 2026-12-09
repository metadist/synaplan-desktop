<script setup lang="ts">
import { computed, nextTick, onActivated, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UnlistenFn } from '@tauri-apps/api/event'
import * as api from '@/services/tauri'
import { useConfigStore } from '@/stores/config'
import { useProjectsStore } from '@/stores/projects'
import { useAssistantsStore } from '@/stores/assistants'
import { useUiStore } from '@/stores/ui'
import { useErrorText } from '@/composables/useErrorText'
import { useProjectName } from '@/composables/useProjectName'
import { turnNeedsFileTools } from '@/lib/turnRouting'
import { useChatActivity, type RetryAttempt, type UiMessage } from '@/composables/useChatActivity'
import { useChatSession } from '@/composables/useChatSession'
import { createTurnClock, useStreamTurn } from '@/composables/useStreamTurn'
import { useAgentTurn } from '@/composables/useAgentTurn'
import { useFollowUps } from '@/composables/useFollowUps'
import { useChatModel } from '@/composables/useChatModel'
import ChatComposer from '@/components/ChatComposer.vue'
import ResearchHost from '@/components/research/ResearchHost.vue'
import ChatThread from '@/components/ChatThread.vue'
import ChatThreadList from '@/components/ChatThreadList.vue'
import ChatToolbar from '@/components/ChatToolbar.vue'
import ExecutionConsentDialog from '@/components/ExecutionConsentDialog.vue'
import ProjectPanel from '@/components/ProjectPanel.vue'
import type { ActivityPhase } from '@/components/ChatActivity.vue'

const { t } = useI18n()
const config = useConfigStore()
const projects = useProjectsStore()
const assistants = useAssistantsStore()
const ui = useUiStore()
const errorText = useErrorText()
const projectName = useProjectName()

const projectId = computed(() => projects.active?.id ?? '')
const messages = ref<UiMessage[]>([])
const input = ref('')
const sending = ref(false)
const error = ref('')
const errorCode = ref('')
const retryAttempt = ref<RetryAttempt | null>(null)
const activity = ref<ActivityPhase | null>(null)
const clock = createTurnClock()
const threadAssistantId = ref<number | null>(null)
const threadRef = ref<{ scrollToBottom: (force?: boolean) => Promise<void> } | null>(null)
const composerRef = ref<{ focus: () => void; cancelTake: () => Promise<void> } | null>(null)
const composerDrafts = new Map<string, string>()
const showConsent = ref(false)
const pendingText = ref('')
/** A message is being read for what it asks: a second send waits for the first. */
const routing = ref(false)
/** True when Agents handed us a starter — send as a skill turn even if tiles are still loading. */
const pendingAgent = ref(false)
const researchAvailable = ref(false)
const researchOn = ref(false)

/** The history column is a 60px rail when folded; the pill and the rail's own button flip it. */
const historyOpen = computed(() => !ui.historyCollapsed)
function toggleHistory(): void {
  ui.setHistoryCollapsed(!ui.historyCollapsed)
}

/** The project's Chat model, shown as the provider id (never the full key). */
const chatModel = computed(() => projects.active?.models.chat ?? '')
const chatModelLabel = computed(() => {
  const parts = chatModel.value.split(':')
  return parts.length >= 3 ? parts.slice(1, -1).join(':') : chatModel.value
})
const hasChatModel = computed(() => chatModel.value !== '')
const chatFacts = useChatModel((failure) => {
  error.value = errorText(failure)
})
const webSearchOn = computed(() => projects.active?.webSearch === true)

/** The Assistant pinned on the open thread; `null` follows the project default. */
const boundAssistants = computed(() =>
  (projects.active?.assistantIds ?? [])
    .map((id) => assistants.byId.get(id))
    .filter((assistant): assistant is api.Assistant => assistant !== undefined),
)
const assistantInForce = computed<number | null>(
  () => threadAssistantId.value ?? projects.active?.defaultAssistantId ?? null,
)
const assistantLabel = computed(() =>
  assistantInForce.value === null
    ? ''
    : assistants.name(assistantInForce.value) || t('assistants.one'),
)
const showAssistantChip = computed(() => (projects.active?.assistantIds.length ?? 0) > 0)

function focusComposer(): void {
  composerRef.value?.focus()
}

async function scrollToBottom(force = false): Promise<void> {
  await threadRef.value?.scrollToBottom(force)
}

function clearInput(): void {
  input.value = ''
}

const {
  threads,
  notes,
  knowledge,
  panelTab,
  dragging,
  picking,
  noteCount,
  notesBump,
  fileCount,
  chatCount,
  executionConsent,
  composerArmed,
  webSearchBusy,
  projectSkills,
  enabledSkillCount,
  agentMode,
  studioCards,
  showStudio,
  showWelcome,
  togglePanel,
  openPanel,
  newNote,
  toggleWebSearch,
  onNoteButton,
  keepMessage,
  openKeptNote,
  addFiles,
  onDrop,
  persistThread,
  refreshKnowledge,
  openThread,
  removeThread,
  refreshSkillState,
  armComposer,
  applyTaskPrompt,
  saveStudioTiles,
  newChat,
  dispose,
} = useChatSession({
  projectId,
  messages,
  input,
  sending,
  error,
  errorCode,
  retryAttempt,
  clock,
  threadAssistantId,
  chatModel,
  scrollToBottom,
  focusComposer,
})

/** A starter belongs to the chat it was queued for; a new chat or project drops it. */
function onNewChat(): void {
  pendingAgent.value = false
  newChat()
}

function onPickAssistant(assistantId: number | null): void {
  threadAssistantId.value = assistantId
  if (threads.current.value) {
    void persistThread()
  }
}

const { showActivity, activityPhase, streamingReply } = useChatActivity(messages, sending, activity)

const stream = useStreamTurn({
  messages,
  sending,
  activity,
  error,
  errorCode,
  retryAttempt,
  clock,
  projectId,
  chatModel,
  threadAssistantId,
  webSearchOn,
  scrollToBottom,
  persistThread,
  refreshKnowledge,
  clearInput,
})
const agent = useAgentTurn({
  appendAssistantText: stream.appendAssistantText,
  finishTurn: stream.finishTurn,
  onStreamError: stream.onStreamError,
})

const followUps = useFollowUps({ messages, input, sending, send })

const unlisteners: UnlistenFn[] = []

/** A finished-research notification brought the window back: open that chat. */
async function consumeResearchOpen(): Promise<void> {
  const pending = await api.researchTakeOpen().catch(() => null)
  if (!pending?.chatId || pending.projectId !== projectId.value) {
    return
  }
  ui.setView('chat')
  researchOn.value = true
  await openThread(pending.chatId)
}

function onWindowFocus(): void {
  void consumeResearchOpen()
}

onMounted(async () => {
  unlisteners.push(
    ...(await stream.listen()),
    ...(await agent.listen()),
    await api.onFileDrop((event) => onDrop(event)),
  )
  await refreshSkillState()
  void assistants.load()
  await threads.refresh().catch(() => undefined)
  void notes.refresh()
  void knowledge.refresh()
  consumePendingChat()
  window.addEventListener('focus', onWindowFocus)
})

// Coming back from Notes / Files / Agents: refresh pills and take a starter prompt.
onActivated(() => {
  void notes.refresh()
  void knowledge.refresh()
  void refreshSkillState().then(() => consumePendingChat())
})

watch(
  () => ui.pendingChat,
  (pending) => {
    if (pending && ui.view === 'chat') {
      consumePendingChat()
    }
  },
)

function consumePendingChat(): void {
  const pending = ui.takePendingChat()
  if (!pending) {
    return
  }
  input.value = pending.prompt
  pendingAgent.value = true
  armComposer()
  void nextTick(() => {
    focusComposer()
    if (pending.autoSend) {
      void send()
    }
  })
}

// Switching project: stop any stream/dictation and restore that project's draft.
watch(projectId, async (next, prev) => {
  stream.bumpTurn()
  if (sending.value) {
    await stream.stop()
    sending.value = false
  }
  showConsent.value = false
  activity.value = null
  pendingText.value = ''
  pendingAgent.value = false
  if (composerRef.value) {
    await composerRef.value.cancelTake()
  }
  if (prev) {
    composerDrafts.set(prev, input.value)
  }
  messages.value = []
  error.value = ''
  errorCode.value = ''
  retryAttempt.value = null
  clock.currentAttempt = null
  clock.pendingDocument = false
  input.value = next ? (composerDrafts.get(next) ?? '') : ''
  threadAssistantId.value = null
  dragging.value = false
})

onUnmounted(() => {
  window.removeEventListener('focus', onWindowFocus)
  unlisteners.forEach((unlisten) => unlisten())
  dispose()
})

watch(
  () => config.pollStatus?.lastErrorCode,
  (code, prev) => {
    if (prev && !code && (errorCode.value === 'unreachable' || errorCode.value === 'network')) {
      error.value = ''
      errorCode.value = ''
    }
  },
)

function onResearchExport(text: string): void {
  input.value = text
  pendingAgent.value = true
  void send()
}

/** Done once the message is out, a question to the person came up first, or nothing was sent. */
async function send(): Promise<void> {
  const text = input.value.trim()
  if (!text || sending.value || routing.value || !hasChatModel.value || !projectId.value) {
    return
  }
  const useAgent = agentMode.value || pendingAgent.value || turnNeedsFileTools(text)
  // A skill turn asks for execution consent once. Naming a file does not:
  // list, read and write need no skill, and run_program stays behind consent.
  if ((agentMode.value || pendingAgent.value) && !executionConsent.value) {
    await askUnlessSite(text)
    return
  }
  pendingAgent.value = false
  void stream.dispatchSend(text, useAgent, executionConsent.value)
}

/** A website is written, not run: its turn goes out without the question about programs. */
async function askUnlessSite(text: string): Promise<void> {
  const sendProject = projectId.value
  // The chat the message was written in. A new chat, or another one opened
  // meanwhile, holds a list of its own: the message is not sent into it.
  const chat = messages.value
  routing.value = true
  const site = await stream.isSiteTurn(text)
  routing.value = false
  if (projectId.value !== sendProject || messages.value !== chat || sending.value) {
    return
  }
  if (site) {
    // The send reads the message once more. Should it then be no site turn
    // after all, it runs as a skill turn without programs.
    pendingAgent.value = false
    void stream.dispatchSend(text, true, false)
    return
  }
  pendingText.value = text
  showConsent.value = true
}

async function confirmConsent(allow: boolean): Promise<void> {
  const text = pendingText.value
  const sendProject = projectId.value
  showConsent.value = false
  pendingText.value = ''
  if (!text || !sendProject) {
    return
  }
  if (allow) {
    try {
      await api.setExecutionConsent()
      executionConsent.value = true
    } catch {
      // If persisting fails we still proceed for this turn without exec.
    }
  }
  pendingAgent.value = false
  if (projectId.value !== sendProject) {
    return
  }
  await stream.dispatchSend(text, true, allow)
}

/** Escape or a click beside the card: nothing is sent and the text stays in the composer. */
function dismissConsent(): void {
  showConsent.value = false
  pendingText.value = ''
  focusComposer()
}

function onCommandFailed(failure: unknown): void {
  error.value = errorText(failure)
}

const hasVoiceModel = computed(() => (projects.active?.models.voice ?? '') !== '')
/** The project's dictation language; empty legacy value shows as auto-detect. */
const dictationLanguage = computed(() => projects.active?.dictationLanguage || 'auto')

/** Persist the dictation language on the project so every take (and the label) uses it. */
async function onSetDictationLanguage(code: string): Promise<void> {
  const project = projects.active
  if (!project || code === project.dictationLanguage) {
    return
  }
  try {
    await projects.update(project.id, { dictationLanguage: code })
  } catch (failure) {
    error.value = errorText(failure)
  }
}

function onDictationError(failure: unknown): void {
  error.value = errorText(failure)
}
</script>

<template>
  <section class="chat" :class="{ dragging }">
    <ChatThreadList
      :threads="threads.threads.value"
      :current-id="threads.current.value?.id ?? null"
      :busy="sending"
      :collapsed="!historyOpen"
      @open="openThread"
      @new="onNewChat"
      @remove="removeThread"
      @toggle="toggleHistory"
    />

    <div class="chat-main">
      <ChatToolbar
        :project-label="projectName(projects.active)"
        :thread-title="threads.current.value?.title || ''"
        :bound-assistants="boundAssistants"
        :thread-assistant-id="threadAssistantId"
        :default-assistant-name="assistants.name(projects.active?.defaultAssistantId ?? null)"
        :show-assistant-chip="showAssistantChip"
        :assistant-in-force="assistantInForce"
        :assistant-label="assistantLabel"
        :sending="sending"
        :agent-mode="agentMode"
        :enabled-skill-count="enabledSkillCount"
        :has-chat-model="hasChatModel"
        :chat-model-label="chatModelLabel"
        :chat-model-place="chatFacts.place.value"
        :history-open="historyOpen"
        :chat-count="chatCount"
        :note-count="noteCount"
        :file-count="fileCount"
        :panel-tab="panelTab"
        :notes-bump="notesBump"
        :picking="picking"
        @open-project-settings="ui.setView('project')"
        @pick-assistant="onPickAssistant"
        @open-agents="ui.setView('agents')"
        @open-models="ui.setView('models')"
        @toggle-history="toggleHistory"
        @toggle-panel="togglePanel"
        @new-note="newNote"
        @add-files="addFiles"
      />

      <p v-if="!hasChatModel" class="banner banner-warn no-model" data-testid="chat-no-model">
        {{ t('chat.noChatModel') }}
        <button class="btn-link" type="button" @click="ui.setView('models')">
          {{ t('chat.pickModel') }} →
        </button>
        <button
          class="btn-link"
          type="button"
          data-testid="chat-ask-parrot"
          @click="ui.askParrot()"
        >
          {{ t('chat.helpChoose') }} →
        </button>
      </p>

      <div class="chat-scroll">
        <ChatThread
          ref="threadRef"
          :messages="messages"
          :show-studio="showStudio"
          :studio-cards="studioCards"
          :project-skills="projectSkills"
          :show-welcome="showWelcome"
          :project-label="projectName(projects.active)"
          :agent-mode="agentMode"
          :sending="sending"
          :web-on="webSearchOn"
          :show-activity="showActivity"
          :activity-phase="activityPhase"
          :streaming-reply="streamingReply"
          @pick="applyTaskPrompt"
          @save="saveStudioTiles"
          @focus-composer="focusComposer"
          @add-files="addFiles"
          @new-note="newNote"
          @keep="keepMessage"
          @open-note="openKeptNote"
          @failed="onCommandFailed"
          @next="followUps.take"
          @research="researchOn = true"
        />

        <ResearchHost
          :open="researchOn"
          :project-id="projectId"
          :chat-id="threads.current.value?.id ?? ''"
          :web-on="webSearchOn"
          :file-count="fileCount"
          :skills="projectSkills"
          :saved="threads.current.value?.research ?? null"
          @available="researchAvailable = $event"
          @export="onResearchExport"
          @remember="threads.rememberResearch($event)"
          @doctor="ui.setView('doctor')"
        />
      </div>

      <div v-if="error || retryAttempt" class="chat-error-row">
        <p v-if="error" class="banner banner-error chat-error" role="alert">{{ error }}</p>
        <button
          v-if="retryAttempt && !sending"
          class="btn btn-ghost"
          type="button"
          data-testid="chat-resend"
          @click="stream.resend()"
        >
          {{ t('chat.resend') }}
        </button>
      </div>

      <ChatComposer
        ref="composerRef"
        v-model="input"
        :picking="picking"
        :web-search-on="webSearchOn"
        :web-search-busy="webSearchBusy"
        :project-id="projectId"
        :sending="sending"
        :has-chat-model="hasChatModel"
        :agent-mode="agentMode"
        :has-voice-model="hasVoiceModel"
        :dictation-language="dictationLanguage"
        :armed="composerArmed"
        :studio-open="showStudio"
        :research-available="researchAvailable"
        :research-on="researchOn"
        :thinking-levels="chatFacts.levels.value"
        :thinking-level="chatFacts.level.value"
        :thinking-standard="chatFacts.standardLevel.value"
        @set-thinking="chatFacts.setLevel"
        @send="send"
        @toggle-research="researchOn = !researchOn"
        @stop="stream.stop()"
        @add-files="addFiles"
        @note="onNoteButton"
        @toggle-web="toggleWebSearch"
        @update:language="onSetDictationLanguage"
        @dictation-error="onDictationError"
      />
    </div>

    <ProjectPanel
      v-if="panelTab"
      :tab="panelTab"
      :project="projects.active"
      :notes="notes"
      :knowledge="knowledge"
      @close="panelTab = null"
      @tab="openPanel"
      @add-files="addFiles"
    />

    <div v-if="dragging" class="drop-overlay" data-testid="chat-drop-overlay">
      <div class="drop-card">
        <span class="drop-icon" aria-hidden="true">📎</span>
        {{ t('chat.dropHere', { name: projectName(projects.active) }) }}
      </div>
    </div>

    <ExecutionConsentDialog v-if="showConsent" @answer="confirmConsent" @dismiss="dismissConsent" />
  </section>
</template>

<style scoped src="./chat-view.css"></style>
