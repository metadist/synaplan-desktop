<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import DictationButton from '@/components/DictationButton.vue'
import ResearchComposer from '@/components/research/ResearchComposer.vue'
import ThinkingLevel from '@/components/ThinkingLevel.vue'
import { researchStartBlock, type ResearchDraft } from '@/lib/researchRun'

const props = defineProps<{
  modelValue: string
  picking: boolean
  webSearchOn: boolean
  webSearchBusy: boolean
  projectId: string
  sending: boolean
  hasChatModel: boolean
  agentMode: boolean
  hasVoiceModel: boolean
  dictationLanguage: string
  armed: boolean
  studioOpen: boolean
  researchAvailable?: boolean
  researchOn?: boolean
  /** Set while Research is on and the box can start a run. The same box is the question. */
  researchDraft?: ResearchDraft | null
  /** The thinking levels the Chat model takes; empty shows no level. */
  thinkingLevels?: string[]
  thinkingLevel?: string
  thinkingStandard?: string
  /** The last message stands here to be changed: sending replaces it and its answer. */
  editing?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
  send: []
  /** The message being changed stays as it was. */
  cancelEdit: []
  stop: []
  addFiles: []
  note: []
  toggleWeb: []
  toggleResearch: []
  startResearch: [choice: { depth: string; web: boolean; files: boolean }]
  setThinking: [level: string]
  'update:language': [code: string]
  dictationError: [error: unknown]
}>()

const { t } = useI18n()
const composerInput = ref<HTMLTextAreaElement | null>(null)
const researchDepth = ref('standard')
const researchWeb = ref(true)
const researchFiles = ref(false)
const dictationButton = ref<{ cancel: () => Promise<void> } | null>(null)
const dictating = ref(false)
let takeBase = ''
/** The take that runs may write into the box. One that was dropped writes nothing, however late. */
let takeLive = false

const draft = computed({
  get: () => props.modelValue,
  set: (value: string) => emit('update:modelValue', value),
})

const canKeepDraft = computed(() => props.modelValue.trim() !== '')

/** Research uses this box. A message being changed still sends as a chat edit. */
const researchMode = computed(() => !!props.researchDraft && !props.editing)

const researchBlock = computed(() => {
  const draft = props.researchDraft
  if (!draft || props.editing) {
    return null
  }
  return researchStartBlock({
    question: props.modelValue,
    web: researchWeb.value,
    files: researchFiles.value,
    webAvailable: draft.webAvailable,
    filesReady: draft.filesReady,
    depth: researchDepth.value,
    thoroughBusy: draft.thoroughBusy,
    standardLeft: draft.standardLeft,
    thoroughLeft: draft.thoroughLeft,
  })
})

watch(
  () => props.researchDraft?.depths.join('\n') ?? '',
  () => {
    const depths = props.researchDraft?.depths ?? []
    if (depths.length > 0 && !depths.includes(researchDepth.value)) {
      researchDepth.value = depths.includes('standard') ? 'standard' : depths[0]
    }
  },
)

watch(
  () => props.researchDraft?.webAvailable,
  (available) => {
    if (available === false) {
      researchWeb.value = false
    }
  },
)

watch(
  () => props.researchDraft?.filesReady,
  (ready) => {
    if ((ready ?? 0) < 1) {
      researchFiles.value = false
    }
  },
)

// The button unmounts without an event when the voice model goes away mid-take.
watch(
  () => props.hasVoiceModel,
  (on) => {
    if (!on) {
      takeLive = false
      dictating.value = false
    }
  },
)

function focus(): void {
  composerInput.value?.focus()
}

/** Put the cursor on a part of the text, so the next key replaces it. */
function select(start: number, end: number): void {
  composerInput.value?.focus()
  composerInput.value?.setSelectionRange(start, end)
}

/** Drops the take that runs. From this call on it writes nothing more into the box. */
async function cancelTake(): Promise<void> {
  takeLive = false
  if (dictationButton.value) {
    await dictationButton.value.cancel()
  }
  dictating.value = false
}

function onKeydown(event: KeyboardEvent): void {
  // Escape lets a message that is being changed be. One that closes an IME candidate does not.
  if (event.key === 'Escape' && props.editing && !event.isComposing) {
    event.preventDefault()
    emit('cancelEdit')
    return
  }
  // Enter that confirms an IME candidate is not a send.
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) {
    return
  }
  event.preventDefault()
  // A take still writes into the box when it ends; sending now would bring the text back.
  if (!dictating.value) {
    submit()
  }
}

function submit(): void {
  if (researchMode.value) {
    if (researchBlock.value || props.researchDraft?.busy) {
      return
    }
    emit('startResearch', {
      depth: researchDepth.value,
      web: researchWeb.value,
      files: researchFiles.value,
    })
    return
  }
  emit('send')
}

function onDictationStart(): void {
  dictating.value = true
  takeLive = true
  takeBase = props.modelValue
}

function writeTake(text: string): void {
  if (!takeLive) {
    return
  }
  const glue = takeBase !== '' && !/\s$/.test(takeBase) ? ' ' : ''
  emit('update:modelValue', text ? takeBase + glue + text : takeBase)
}

function onDictationDone(text: string): void {
  writeTake(text)
  takeLive = false
  dictating.value = false
  void nextTick(() => composerInput.value?.focus())
}

// An error is no end: a take that could not be corrected still hands over
// what it heard. Only a take that was dropped, or is done, writes no more.
function onDictationError(error: unknown): void {
  dictating.value = false
  emit('dictationError', error)
}

defineExpose({ focus, select, cancelTake })
</script>

<template>
  <div
    class="composer"
    :class="{ 'studio-open': studioOpen, armed, 'research-open': researchMode }"
  >
    <div class="composer-tools">
      <button
        class="tool-btn"
        type="button"
        :disabled="picking"
        :title="t('chat.attachFiles')"
        :aria-label="t('chat.attachFiles')"
        data-testid="composer-add-files"
        @click="emit('addFiles')"
      >
        📎
      </button>
      <button
        class="tool-btn"
        :class="{ keep: canKeepDraft }"
        type="button"
        :title="canKeepDraft ? t('chat.keepDraft') : t('chat.attachNote')"
        :aria-label="canKeepDraft ? t('chat.keepDraft') : t('chat.attachNote')"
        data-testid="composer-new-note"
        @click="emit('note')"
      >
        📝<span v-if="canKeepDraft" class="tool-label">{{ t('chat.keepShort') }}</span>
      </button>
      <button
        class="tool-btn web"
        :class="{ on: webSearchOn }"
        type="button"
        :disabled="webSearchBusy || !projectId"
        :aria-pressed="webSearchOn"
        :title="webSearchOn ? t('chat.webSearchOnHint') : t('chat.webSearchOffHint')"
        :aria-label="webSearchOn ? t('chat.webSearchOnHint') : t('chat.webSearchOffHint')"
        data-testid="composer-web-search"
        @click="emit('toggleWeb')"
      >
        🌐<span class="tool-label">{{ t('chat.webSearchShort') }}</span>
      </button>
      <button
        v-if="researchAvailable"
        class="tool-btn labeled"
        :class="{ on: researchOn }"
        type="button"
        :aria-pressed="!!researchOn"
        :aria-expanded="researchMode"
        aria-controls="composer-research-options"
        data-testid="composer-research"
        @click="emit('toggleResearch')"
      >
        <span class="tool-label">{{ t('research.chip') }}</span>
      </button>
      <ThinkingLevel
        :levels="thinkingLevels ?? []"
        :value="thinkingLevel ?? ''"
        :standard="thinkingStandard ?? ''"
        :disabled="sending || !projectId"
        @change="emit('setThinking', $event)"
      />
    </div>
    <div v-if="editing" class="composer-edit" data-testid="composer-editing">
      <span role="status">✎ {{ t('chat.edit.bar') }}</span>
      <button
        class="btn-link"
        type="button"
        data-testid="composer-edit-cancel"
        @click="emit('cancelEdit')"
      >
        {{ t('common.cancel') }}
      </button>
    </div>
    <div class="composer-row">
      <textarea
        ref="composerInput"
        v-model="draft"
        class="input composer-input"
        rows="1"
        :placeholder="
          researchMode
            ? t('research.placeholder')
            : agentMode
              ? t('chat.placeholderSkills')
              : t('chat.placeholder')
        "
        :disabled="!hasChatModel"
        :data-testid="researchMode ? 'research-question' : undefined"
        @keydown="onKeydown"
      ></textarea>
      <DictationButton
        v-if="hasVoiceModel"
        ref="dictationButton"
        :project-id="projectId"
        :language="dictationLanguage"
        :disabled="sending || !hasChatModel"
        @start="onDictationStart"
        @interim="writeTake"
        @done="onDictationDone"
        @error="onDictationError"
        @update:language="emit('update:language', $event)"
      />
      <button v-if="sending" class="btn btn-ghost" type="button" @click="emit('stop')">
        {{ t('chat.stop') }}
      </button>
      <button
        v-else
        class="btn btn-primary"
        type="button"
        :disabled="
          researchMode
            ? !hasChatModel || dictating || !!researchBlock || !!researchDraft?.busy
            : !hasChatModel || dictating || modelValue.trim().length === 0
        "
        :data-testid="researchMode ? 'research-start' : undefined"
        @click="submit"
      >
        {{ researchMode ? t('research.start') : t('chat.send') }}
      </button>
    </div>
    <ResearchComposer
      v-if="researchMode && researchDraft"
      :question="modelValue"
      :depth="researchDepth"
      :web="researchWeb"
      :files="researchFiles"
      :web-available="researchDraft.webAvailable"
      :files-ready="researchDraft.filesReady"
      :depths="researchDraft.depths"
      :thorough-busy="researchDraft.thoroughBusy"
      :standard-left="researchDraft.standardLeft"
      :thorough-left="researchDraft.thoroughLeft"
      @update:depth="researchDepth = $event"
      @update:web="researchWeb = $event"
      @update:files="researchFiles = $event"
    />
  </div>
</template>

<style scoped>
.composer {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 0.55rem;
  padding: 0.7rem 1rem 0.85rem;
  border-top: 1px solid var(--border);
  background: var(--bg-card);
  position: relative;
  z-index: 2;
}

.composer.studio-open {
  background: var(--accent-soft);
  border-top: 2px solid var(--accent);
  padding: 1rem 1.2rem 1.05rem;
}

.composer-tools {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
  align-items: center;
}

.composer-row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  align-items: flex-end;
}

/* Says what a send does while the last message is being changed. */
.composer-edit {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.8rem;
  padding: 0.35rem 0.65rem;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  color: var(--txt);
  font-size: 0.8rem;
}

.composer-edit .btn-link {
  flex-shrink: 0;
  font-weight: 550;
}

.tool-btn {
  min-width: 40px;
  min-height: 36px;
  height: auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--bg-card);
  color: var(--txt);
  font-size: 1.05rem;
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    background 0.12s ease,
    color 0.12s ease;
}

.tool-btn:hover {
  border-color: var(--accent);
}

.tool-btn:disabled {
  opacity: 0.55;
  cursor: default;
}

.tool-btn.keep {
  width: auto;
  padding: 0 0.7rem 0 0.55rem;
  grid-auto-flow: column;
  gap: 0.35rem;
  border-color: var(--accent);
  background: var(--accent-soft);
}

.tool-label {
  font-size: 0.8rem;
  font-weight: 650;
  color: var(--txt);
}

.tool-btn.labeled,
.tool-btn.web {
  width: auto;
  padding: 0.35rem 0.75rem;
  gap: 0.35rem;
  white-space: nowrap;
}

.tool-btn.on {
  border-color: transparent;
  background: var(--btn-solid);
  color: var(--btn-solid-text);
}

.tool-btn.on .tool-label {
  color: var(--btn-solid-text);
}

.composer-input {
  flex: 1 1 14rem;
  min-width: min(100%, 12rem);
  resize: none;
  max-height: 140px;
  min-height: 40px;
}

.composer-row > .btn {
  flex-shrink: 0;
  white-space: nowrap;
}

.composer.studio-open .composer-input {
  min-height: 72px;
  border-color: var(--accent);
  border-width: 2px;
  background: var(--bg-card);
}

.composer.research-open {
  border-top: 2px solid var(--accent);
}

.composer.research-open .composer-input {
  min-height: 64px;
}

.composer.armed .composer-input {
  animation: composer-armed 0.9s ease;
}

@keyframes composer-armed {
  0% {
    box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 45%, transparent);
  }
  40% {
    box-shadow: 0 0 0 6px color-mix(in srgb, var(--accent) 22%, transparent);
  }
  100% {
    box-shadow: 0 0 0 0 transparent;
  }
}
</style>
