<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import ChatActivity, { type ActivityPhase } from '@/components/ChatActivity.vue'
import ChatWelcome from '@/components/ChatWelcome.vue'
import MessageText from '@/components/MessageText.vue'
import NextSteps from '@/components/NextSteps.vue'
import PagePreview from '@/components/PagePreview.vue'
import SiteCard from '@/components/SiteCard.vue'
import SourceChips from '@/components/SourceChips.vue'
import TaskStudio from '@/components/TaskStudio.vue'
import TurnSteps from '@/components/TurnSteps.vue'
import type { TaskCard } from '@/composables/useTaskStudio'
import type { UiMessage } from '@/composables/useChatActivity'
import { useStickToBottom } from '@/composables/useStickToBottom'

const props = defineProps<{
  messages: UiMessage[]
  showStudio: boolean
  studioCards: TaskCard[]
  projectSkills: api.Skill[]
  showWelcome: boolean
  researchAvailable?: boolean
  projectLabel: string
  /** What the project is for; `null` when it does not say. */
  purpose?: string | null
  agentMode: boolean
  /** A turn is in flight: the steps of the last answer are live. */
  sending?: boolean
  /** The project searches the web. */
  webOn?: boolean
  /** The last message of the person stands in the composer to be changed. */
  editing?: boolean
  showActivity: boolean
  activityPhase: ActivityPhase
  streamingReply: boolean
  /**
   * When this chat holds a research run, the moment it started. The run is
   * drawn in the same list, before every later message.
   */
  researchAt?: string
}>()

const emit = defineEmits<{
  pick: [card: TaskCard]
  save: [tiles: string[]]
  focusComposer: []
  addFiles: []
  newNote: []
  research: []
  keep: [index: number]
  openNote: [name: string]
  failed: [error: unknown]
  /** From the row under the last answer: `null` asks again, a text is sent. */
  next: [text: string | null]
  /** The last message of the person is to be changed. */
  edit: []
  /** An idea to start with, for the composer. */
  starter: [text: string]
  /** The person said what the project is for; `''` takes it back. */
  purpose: [purpose: string]
}>()

const { t } = useI18n()

/** Only the last answer can belong to the turn that is running. */
function isLiveTurn(index: number): boolean {
  return props.sending === true && index === props.messages.length - 1
}

/**
 * The answer the row of next steps stands under: the last message, once no
 * turn runs, when it is an answer with words to a question of the person.
 */
/** Where the research run sits in this list: before the first later message. */
const researchIndex = computed(() => {
  const at = Date.parse(props.researchAt ?? '')
  if (!props.researchAt || Number.isNaN(at)) {
    return props.messages.length
  }
  const index = props.messages.findIndex((message) => {
    const created = Date.parse(message.createdAt ?? '')
    return !Number.isNaN(created) && created > at
  })
  return index === -1 ? props.messages.length : index
})

const nextStepsAt = computed(() => {
  const at = props.messages.length - 1
  const answer = props.messages[at]
  const asked = props.messages[at - 1]?.role === 'user'
  const answered = answer?.role === 'assistant' && answer.content.trim() !== ''
  return !props.sending && asked && answered ? at : -1
})

/**
 * The message the person can change: the one before the last answer, once no
 * turn runs. Sent again from the composer it takes the place of both.
 */
const editAt = computed(() => {
  const at = props.messages.length - 2
  const asked = props.messages[at]?.role === 'user'
  const answered = props.messages[at + 1]?.role === 'assistant'
  return !props.sending && asked && answered ? at : -1
})

const copiedIndex = ref<number | null>(null)
const listEl = ref<HTMLElement | null>(null)
let copiedTimer: ReturnType<typeof setTimeout> | undefined

// The welcome of an empty chat and the task cards stand in the list too, and are no messages.
const { following, scrollToBottom } = useStickToBottom(listEl, (child) =>
  child.classList.contains('msg'),
)

// What a turn leaves when it ends (its receipt, the sources, the next steps)
// is followed the way its words were: only while the person is at the end.
watch(
  () => props.sending,
  (now, was) => {
    if (was && !now) {
      void scrollToBottom()
    }
  },
)

async function copyMessage(index: number, content: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(content)
    copiedIndex.value = index
    clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => {
      copiedIndex.value = null
    }, 1500)
  } catch {
    // Clipboard unavailable; ignore.
  }
}

function previewSrc(artifact: api.ChatArtifact): string {
  return api.localFileUrl(artifact.path)
}

async function openArtifact(artifact: api.ChatArtifact): Promise<void> {
  try {
    await api.openPath(artifact.path)
  } catch (error) {
    emit('failed', error)
  }
}

async function revealFolder(path: string): Promise<void> {
  try {
    await api.revealPath(path)
  } catch (error) {
    emit('failed', error)
  }
}

onUnmounted(() => clearTimeout(copiedTimer))

defineExpose({ scrollToBottom })
</script>

<template>
  <div ref="listEl" class="messages">
    <TaskStudio
      v-if="showStudio"
      :cards="studioCards"
      :skills="projectSkills"
      @pick="emit('pick', $event)"
      @save="emit('save', $event)"
    />

    <ChatWelcome
      v-else-if="showWelcome"
      :project-label="projectLabel"
      :agent-mode="agentMode"
      :research-available="researchAvailable"
      :purpose="purpose"
      @focus-composer="emit('focusComposer')"
      @add-files="emit('addFiles')"
      @new-note="emit('newNote')"
      @research="emit('research')"
      @starter="emit('starter', $event)"
      @purpose="emit('purpose', $event)"
    />

    <template v-for="(m, i) in messages" :key="i">
      <div v-if="i === researchIndex" class="research-in-thread">
        <slot name="research" />
      </div>
      <div
        class="msg"
        :class="[m.role, { changing: editing && (i === editAt || i === editAt + 1) }]"
      >
        <div class="msg-role muted">
          {{ m.role === 'user' ? t('chat.you') : t('chat.assistant') }}
        </div>

        <!-- While the turn runs its steps lead; afterwards they fold under the answer. -->
        <TurnSteps
          v-if="m.steps?.length && isLiveTurn(i)"
          :steps="m.steps"
          :thinking="m.thinking"
          live
        />

        <div v-if="m.role === 'assistant' && (m.content || !m.steps?.length)" class="msg-body">
          <MessageText :content="m.content" @failed="emit('failed', $event)" />
          <div v-if="m.content" class="msg-actions">
            <button class="copy" type="button" @click="copyMessage(i, m.content)">
              {{ copiedIndex === i ? t('chat.copied') : t('chat.copy') }}
            </button>
            <button
              v-if="m.noteName"
              class="copy kept"
              type="button"
              :data-testid="`msg-kept-${i}`"
              @click="emit('openNote', m.noteName)"
            >
              {{ t('chat.kept') }}
            </button>
            <button
              v-else
              class="copy"
              type="button"
              :data-testid="`msg-keep-${i}`"
              @click="emit('keep', i)"
            >
              {{ t('chat.keep') }}
            </button>
          </div>
        </div>
        <div v-else-if="m.role === 'user'" class="msg-body">{{ m.content }}</div>
        <div v-if="i === editAt" class="msg-actions">
          <span v-if="editing" class="changing-note" data-testid="chat-edit-note">
            {{ t('chat.edit.note') }}
          </span>
          <button
            v-else
            class="copy"
            type="button"
            :title="t('chat.edit.hint')"
            data-testid="chat-edit-last"
            @click="emit('edit')"
          >
            ✎ {{ t('chat.edit.action') }}
          </button>
        </div>

        <SourceChips
          v-if="m.role === 'assistant' && !isLiveTurn(i)"
          :content="m.content"
          @failed="emit('failed', $event)"
        />

        <TurnSteps
          v-if="m.steps?.length && !isLiveTurn(i)"
          :steps="m.steps"
          :model="m.model"
          :elapsed-ms="m.elapsedMs"
          :outcome="m.outcome"
        />

        <div v-if="m.artifacts && m.artifacts.length" class="artifacts">
          <div class="artifacts-label muted">{{ t('chat.created') }}</div>
          <template v-for="(a, ai) in m.artifacts" :key="ai">
            <SiteCard
              v-if="a.kind === 'site'"
              :path="a.path"
              :name="a.name"
              :index="ai"
              @failed="emit('failed', $event)"
            />
            <div
              v-else
              class="artifact-card"
              :class="{ 'artifact-page-card': a.kind === 'page' }"
              :title="t('chat.open')"
              @click="openArtifact(a)"
            >
              <PagePreview v-if="a.kind === 'page'" :path="a.path" :name="a.name" />
              <img
                v-if="a.kind === 'image' && previewSrc(a)"
                :src="previewSrc(a)"
                :alt="a.name"
                class="artifact-image"
              />
              <audio
                v-else-if="a.kind === 'audio' && previewSrc(a)"
                :src="previewSrc(a)"
                class="artifact-audio"
                controls
                @click.stop
              />
              <video
                v-else-if="a.kind === 'video' && previewSrc(a)"
                :src="previewSrc(a)"
                class="artifact-video"
                controls
                @click.stop
              />
              <span v-else class="artifact-icon" aria-hidden="true">📄</span>
              <span class="artifact-name">{{ a.name }}</span>
              <button
                v-if="a.kind === 'page'"
                class="btn-link artifact-reveal"
                type="button"
                :data-testid="`artifact-open-${ai}`"
                @click.stop="openArtifact(a)"
              >
                {{ t('chat.open') }}
              </button>
              <button
                class="btn-link artifact-reveal"
                type="button"
                @click.stop="revealFolder(a.path)"
              >
                {{ t('chat.reveal') }}
              </button>
            </div>
          </template>
        </div>
      </div>
    </template>

    <div v-if="researchIndex === messages.length" class="research-in-thread">
      <slot name="research" />
    </div>

    <div v-if="showActivity" class="msg assistant" data-testid="chat-working">
      <div v-if="!streamingReply" class="msg-role muted">{{ t('chat.assistant') }}</div>
      <ChatActivity :phase="activityPhase" :compact="streamingReply" />
    </div>

    <!-- While the last message is being changed, its answer is on its way out. -->
    <NextSteps
      v-if="nextStepsAt >= 0 && !editing"
      :complete="!messages[nextStepsAt].outcome"
      :cut="messages[nextStepsAt].outcome === 'cut'"
      :web-on="webOn"
      @next="emit('next', $event)"
    />

    <!-- The person reads further up: new text does not pull them down. -->
    <button
      v-if="!following && messages.length"
      class="jump-latest"
      type="button"
      data-testid="chat-jump-latest"
      @click="scrollToBottom(true)"
    >
      ↓ {{ t('chat.jumpLatest') }}
    </button>
  </div>
</template>

<style scoped>
.messages {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  /* The view is moved by the person and by this component only. A browser
     that moves it by itself when something above changes its height would
     look like the person scrolling up, and the answer would stop following. */
  overflow-anchor: none;
  padding: 1.1rem 1.2rem 0.6rem;
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.msg {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  max-width: 82%;
}

/* The research run is one more entry in this list, not a second pane. */
.research-in-thread {
  align-self: stretch;
  max-width: 100%;
}

.research-in-thread :deep(.research-slot) {
  max-height: none;
  overflow: visible;
}

.research-in-thread :deep(.card),
.research-in-thread :deep(.report) {
  margin: 0;
}

.jump-latest {
  position: sticky;
  bottom: 0.2rem;
  align-self: center;
  flex: none;
  padding: 0.3rem 0.8rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  font-size: 0.78rem;
  cursor: pointer;
  box-shadow: var(--shadow);
}

.jump-latest:hover,
.jump-latest:focus-visible {
  border-color: var(--accent);
  color: var(--accent);
}

.msg.user {
  align-self: flex-end;
  align-items: flex-end;
}

.msg-role {
  font-size: 0.72rem;
}

.msg-body {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  padding: 0.65rem 0.85rem;
  border-radius: var(--radius);
  background: var(--bg-card);
  border: 1px solid var(--border);
}

.msg.assistant .msg-body {
  white-space: normal;
}

.msg.user .msg-body {
  background: var(--accent);
  color: var(--accent-contrast);
  border-color: transparent;
}

.msg-actions {
  display: flex;
  gap: 0.8rem;
}

.copy.kept {
  color: var(--accent);
  opacity: 1;
}

.copy {
  margin-top: 0.4rem;
  background: none;
  border: none;
  padding: 0;
  font: inherit;
  font-size: 0.72rem;
  color: var(--txt-secondary);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.12s ease;
}

.msg:hover .copy,
.copy:focus-visible {
  opacity: 1;
}

/* The message that stands in the composer, and the answer that leaves with it. */
.msg.changing .msg-body {
  outline: 2px dashed var(--border-strong);
  outline-offset: 3px;
}

.changing-note {
  margin-top: 0.4rem;
  font-size: 0.72rem;
  color: var(--txt-secondary);
}

.copy:hover {
  color: var(--accent);
}

.artifacts {
  display: flex;
  flex-direction: column;
  gap: 0.4rem;
}

.artifacts-label {
  font-size: 0.72rem;
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.artifact-card {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  padding: 0.55rem 0.7rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    transform 0.12s ease;
}

.artifact-card:hover {
  border-color: var(--accent);
  transform: translateY(-1px);
}

.artifact-icon {
  font-size: 1.1rem;
}

.artifact-image,
.artifact-video {
  max-width: min(480px, 100%);
  max-height: 360px;
  border-radius: var(--radius);
  object-fit: contain;
  background: var(--bg);
}

.artifact-audio {
  width: min(360px, 100%);
}

.artifact-card:has(.artifact-image),
.artifact-card:has(.artifact-video),
.artifact-card:has(.artifact-audio) {
  flex-wrap: wrap;
}

.artifact-page-card {
  flex-direction: column;
  align-items: stretch;
  width: min(640px, 100%);
}

.artifact-page {
  width: 100%;
  height: 360px;
  border: 0;
  border-radius: var(--radius);
  background: var(--bg);
}

.artifact-name {
  flex: 1;
  font-size: 0.86rem;
  font-weight: 550;
  overflow-wrap: anywhere;
}

.artifact-reveal {
  font-size: 0.78rem;
  white-space: nowrap;
}
</style>
