import { computed, type Ref } from 'vue'
import type { ActivityPhase } from '@/components/ChatActivity.vue'
import type { ChatArtifact } from '@/services/tauri'
import type { TurnOutcome, TurnStep } from '@/lib/turnSteps'

export interface UiMessage {
  role: 'user' | 'assistant'
  content: string
  model?: string
  createdAt?: string
  /** What the turn did to produce this answer. */
  steps?: TurnStep[]
  /** The whole turn in milliseconds, once it is over. */
  elapsedMs?: number
  /** Set when the turn did not run to its end: it failed, or the person stopped it. */
  outcome?: TurnOutcome
  /** Words of the model's thinking while they arrive. Never stored. */
  thinking?: string
  artifacts?: ChatArtifact[]
  /** Set once the answer was kept as a note; opens that note from the message. */
  noteName?: string
}

export interface RetryAttempt {
  text: string
  useAgent: boolean
  allowExec: boolean
}

/**
 * "The system is working" feedback for one turn.
 * A turn must never look frozen. A chat turn and a skill turn show their
 * steps (`TurnSteps`). The card (`ChatActivity`) is for what has no steps:
 * the first moment before the first step, and a picture, a sound or a video
 * being made. The two are never on screen together.
 */
export function useChatActivity(
  messages: Ref<UiMessage[]>,
  sending: Ref<boolean>,
  activity: Ref<ActivityPhase | null>,
) {
  const lastMessage = computed(() => messages.value[messages.value.length - 1])
  /** The running turn lists its steps, so the card steps aside. */
  const hasSteps = computed(
    () => lastMessage.value?.role === 'assistant' && (lastMessage.value.steps?.length ?? 0) > 0,
  )
  /** The answer bubble is already on screen and still growing (or paused). */
  const streamingReply = computed(
    () => lastMessage.value?.role === 'assistant' && (lastMessage.value.content ?? '') !== '',
  )
  const activityPhase = computed<ActivityPhase>(() => activity.value ?? 'thinking')
  const showActivity = computed(() => sending.value && !hasSteps.value)

  return { lastMessage, hasSteps, streamingReply, activityPhase, showActivity }
}
