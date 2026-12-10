<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * Under the last answer: ask the same question again, or take the answer one
 * step further with a short request. A request goes out as the person's next
 * message, in the language of the window. An answer that was cut off says so
 * here and offers to continue first.
 */
const props = defineProps<{
  /** The turn ran to its end, so there is an answer to build on. */
  complete: boolean
  /** The project searches the web, so an answer can be checked there. */
  webOn?: boolean
  /** The model ran out of room: the answer stops in the middle. */
  cut?: boolean
}>()
const emit = defineEmits<{ next: [text: string | null] }>()

const { t } = useI18n()

const requests = computed(() => {
  if (!props.complete) {
    return []
  }
  const kinds = ['shorter', 'detail', 'table']
  if (props.webOn) {
    kinds.push('sources')
  }
  return kinds.map((kind) => ({
    kind,
    label: t(`chat.next.${kind}`),
    text: t(`chat.next.${kind}Text`),
  }))
})
</script>

<template>
  <div class="next" role="group" :aria-label="t('chat.next.label')" data-testid="chat-next">
    <span v-if="cut" class="next-note" data-testid="chat-next-cut">
      {{ t('chat.answerTruncated') }}
    </span>
    <button
      v-if="cut"
      class="next-step first"
      type="button"
      :title="t('chat.next.continueText')"
      data-testid="chat-next-continue"
      @click="emit('next', t('chat.next.continueText'))"
    >
      {{ t('chat.next.continue') }} →
    </button>
    <button
      class="next-step"
      type="button"
      :title="t('chat.next.againHint')"
      data-testid="chat-next-again"
      @click="emit('next', null)"
    >
      ↻ {{ t('chat.next.again') }}
    </button>
    <button
      v-for="request in requests"
      :key="request.kind"
      class="next-step"
      type="button"
      :title="request.text"
      :data-testid="`chat-next-${request.kind}`"
      @click="emit('next', request.text)"
    >
      {{ request.label }}
    </button>
  </div>
</template>

<style scoped>
.next {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem;
}

.next-step {
  padding: 0.2rem 0.65rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: transparent;
  color: var(--txt-secondary);
  font: inherit;
  font-size: 0.76rem;
  cursor: pointer;
  transition:
    border-color 0.12s ease,
    color 0.12s ease;
}

.next-step:hover,
.next-step:focus-visible,
.next-step.first {
  border-color: var(--accent);
  color: var(--accent);
}

.next-note {
  align-self: center;
  margin-inline-end: 0.2rem;
  font-size: 0.76rem;
  color: var(--txt-secondary);
}
</style>
