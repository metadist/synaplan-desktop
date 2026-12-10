<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  isLive,
  listedSteps,
  receiptParts,
  shortModelName,
  stepMs,
  wholeSeconds,
  type StepStatus,
  type TurnOutcome,
  type TurnStep,
} from '@/lib/turnSteps'

/**
 * What a turn does, step by step.
 *
 * While the turn runs, the list is open and the running step moves: the
 * person sees that the question went out, that the model thinks, what is
 * searched, which file is written. When the turn is over the list folds into
 * one line under the answer — the model, the time, the work — and a click
 * opens it again. A turn that failed, or that the person stopped, says so in
 * that line, and a step that did not finish is never worded as done. The words
 * come from the interface language; the app sends only the kind of a step and
 * what it is about.
 */
const props = withDefaults(
  defineProps<{
    steps: TurnStep[]
    /** The turn of this answer is still in flight. */
    live?: boolean
    /** The model that answered, as the project names it. */
    model?: string
    /** The whole turn in milliseconds, once it is over. */
    elapsedMs?: number
    /** Words of the model's thinking while they arrive. Never stored. */
    thinking?: string
    /** Set when the turn did not run to its end. */
    outcome?: TurnOutcome
  }>(),
  { live: false, model: '', elapsedMs: undefined, thinking: '', outcome: undefined },
)

const { t } = useI18n()

/** Seconds are shown for a step that takes a moment, not for a blink. */
const SHOW_SECONDS_FROM_MS = 3000
/** How much of the thinking is shown: the latest words, not the whole train. */
const THINKING_TAIL = 220

const now = ref(Date.now())
let ticker: ReturnType<typeof setInterval> | undefined

function stopTicker(): void {
  if (ticker !== undefined) {
    clearInterval(ticker)
    ticker = undefined
  }
}

watch(
  () => props.live,
  (live) => {
    stopTicker()
    if (live) {
      now.value = Date.now()
      ticker = setInterval(() => {
        now.value = Date.now()
      }, 1000)
    }
  },
  { immediate: true },
)
onUnmounted(stopTicker)

const open = ref(false)
const listed = computed(() => listedSteps(props.steps))
const showList = computed(() => props.live || open.value)
/** Between two steps the turn still runs: say so instead of going quiet. */
const waiting = computed(() => props.live && !isLive(props.steps))

/** Only a step that worked is worded as done; every other one names the attempt. */
function label(step: TurnStep): string {
  return t(`chat.steps.${step.status === 'ok' ? 'done' : 'live'}.${step.kind}`)
}

const MARKS: Record<StepStatus, string> = { running: '', ok: '✓', error: '✕', stopped: '■' }

/** What is said after a step that did not finish. */
function ending(step: TurnStep): string {
  if (step.status === 'error') {
    return t('chat.steps.failed')
  }
  return step.status === 'stopped' ? t('chat.steps.stopped') : ''
}

function seconds(step: TurnStep): string {
  const ms = stepMs(step, now.value)
  if (ms < SHOW_SECONDS_FROM_MS && step.status === 'running') {
    return ''
  }
  const whole = wholeSeconds(ms)
  return whole > 0 ? t('chat.steps.seconds', { seconds: whole }) : ''
}

const thinkingTail = computed(() => {
  const text = props.thinking.trim()
  return text.length > THINKING_TAIL ? `…${text.slice(-THINKING_TAIL)}` : text
})

function showsThinking(step: TurnStep): boolean {
  return step.kind === 'think' && step.status === 'running' && thinkingTail.value !== ''
}

const receipt = computed(() => {
  const parts: string[] = []
  const name = shortModelName(props.model)
  if (name) {
    parts.push(name)
  }
  const total = wholeSeconds(props.elapsedMs ?? 0)
  if (total > 0) {
    parts.push(t('chat.steps.seconds', { seconds: total }))
  }
  // Only work that was done is worded as done. What did not work is one
  // number; the list behind the line says which step it was.
  let failed = 0
  for (const part of receiptParts(props.steps)) {
    failed += part.failed
    if (part.done > 0) {
      const done = t(`chat.steps.done.${part.kind}`)
      parts.push(part.done > 1 ? `${done} ×${part.done}` : done)
    }
  }
  if (failed > 0) {
    parts.push(t('chat.steps.notWorked', { count: failed }))
  }
  if (props.outcome === 'stopped') {
    parts.push(t('chat.steps.turnStopped'))
  } else if (props.outcome === 'failed') {
    parts.push(t('chat.steps.turnFailed'))
  } else if (props.outcome === 'cut') {
    parts.push(t('chat.steps.turnCut'))
  }
  return parts.join(' · ')
})
/** The mark of the whole turn: stopped, something did not work, or all well. */
const turnMark = computed<StepStatus>(() => {
  // A cut answer is no failure: like a stopped one, it is not whole.
  if (props.outcome === 'stopped' || props.outcome === 'cut') {
    return 'stopped'
  }
  const failed = props.outcome === 'failed' || props.steps.some((step) => step.status === 'error')
  return failed ? 'error' : 'ok'
})
</script>

<template>
  <div v-if="steps.length" class="turn-steps" data-testid="turn-steps">
    <button
      v-if="!live"
      class="receipt"
      type="button"
      data-testid="turn-receipt"
      :aria-expanded="open"
      :title="open ? t('chat.steps.hide') : t('chat.steps.show')"
      @click="open = !open"
    >
      <span
        class="receipt-mark"
        :class="{ failed: turnMark === 'error', stopped: turnMark === 'stopped' }"
        aria-hidden="true"
        >{{ MARKS[turnMark] }}</span
      >
      <span class="receipt-text">{{ receipt }}</span>
      <span class="receipt-caret" aria-hidden="true">{{ open ? '▴' : '▾' }}</span>
    </button>

    <ul
      v-if="showList"
      class="step-list"
      :role="live ? 'status' : undefined"
      :aria-live="live ? 'polite' : undefined"
      :aria-label="t('chat.steps.label')"
      data-testid="turn-step-list"
    >
      <li
        v-for="(step, i) in listed"
        :key="i"
        class="step"
        :class="step.status"
        :data-kind="step.kind"
      >
        <span v-if="step.status === 'running'" class="spinner spinner-sm"></span>
        <span v-else class="step-mark" aria-hidden="true">{{ MARKS[step.status] }}</span>
        <span class="step-main">
          <span class="step-label">{{ label(step) }}</span>
          <span v-if="step.detail" class="step-detail">{{ step.detail }}</span>
          <span v-if="ending(step)" class="step-ending">{{ ending(step) }}</span>
          <span v-if="seconds(step)" class="step-seconds">{{ seconds(step) }}</span>
          <span
            v-if="showsThinking(step)"
            class="step-thinking"
            :aria-label="t('chat.steps.thinking')"
            data-testid="turn-thinking"
            >{{ thinkingTail }}</span
          >
        </span>
      </li>
      <li v-if="waiting" class="step running" data-testid="turn-steps-working">
        <span class="spinner spinner-sm"></span>
        <span class="step-main">
          <span class="step-label">{{ t('chat.steps.working') }}</span>
        </span>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.turn-steps {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  margin: 0.15rem 0 0.35rem;
}

.receipt {
  display: inline-flex;
  align-items: baseline;
  gap: 0.4rem;
  align-self: flex-start;
  max-width: 100%;
  padding: 0.15rem 0.45rem;
  border: 1px solid transparent;
  border-radius: var(--radius);
  background: transparent;
  color: var(--txt-secondary);
  font: inherit;
  font-size: 0.76rem;
  text-align: left;
  cursor: pointer;
}

.receipt:hover,
.receipt[aria-expanded='true'] {
  border-color: var(--border);
  background: color-mix(in srgb, var(--accent) 5%, var(--bg-card));
}

.receipt:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.receipt-mark {
  color: var(--ok, #22c55e);
  font-weight: 800;
}

.receipt-mark.failed,
.step.error .step-mark,
.step.error .step-ending {
  color: var(--danger);
}

.receipt-mark.stopped,
.step.stopped .step-mark {
  color: var(--txt-secondary);
}

.receipt-text {
  overflow-wrap: anywhere;
}

.step-list {
  list-style: none;
  margin: 0;
  padding: 0.2rem 0 0.2rem 0.15rem;
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
}

.step {
  display: flex;
  align-items: baseline;
  gap: 0.5rem;
  font-size: 0.82rem;
  color: var(--txt-secondary);
}

.step.running {
  color: var(--txt);
}

.step .spinner {
  align-self: center;
  flex: none;
}

.spinner-sm {
  width: 13px;
  height: 13px;
}

.step-mark {
  flex: none;
  width: 13px;
  text-align: center;
  font-weight: 800;
  color: var(--ok, #22c55e);
}

.step-main {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  column-gap: 0.45rem;
  min-width: 0;
}

.step.running .step-label {
  font-weight: 600;
}

.step-detail {
  overflow-wrap: anywhere;
  color: var(--txt-secondary);
}

.step-detail::before {
  content: '· ';
}

.step-seconds {
  font-size: 0.72rem;
  font-variant-numeric: tabular-nums;
  color: var(--txt-secondary);
}

.step-thinking {
  flex-basis: 100%;
  margin-top: 0.15rem;
  padding-left: 0.6rem;
  border-left: 2px solid var(--border);
  font-size: 0.76rem;
  font-style: italic;
  color: var(--txt-secondary);
  overflow-wrap: anywhere;
}
</style>
