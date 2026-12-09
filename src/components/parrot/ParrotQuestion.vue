<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { PARROT_MAX_QUESTION } from '@/composables/useParrot'

/**
 * A question about the choice, in the person's own words. It goes to the Chat
 * model of the team, and the line under the field says which one and what is
 * sent with it. Without such a model there is nobody to ask, and the field
 * says so instead of sending the question somewhere else.
 */
const props = defineProps<{
  /** The model that would answer, or '' when no Chat model fits the answers. */
  model: string
  asking: boolean
  /** The team is being worked out: a question now would be about the old one. */
  busy: boolean
  reply: string | null
  answeredBy: string | null
  error: string
}>()

const emit = defineEmits<{ ask: [question: string] }>()

const { t } = useI18n()
const question = ref('')

function submit(): void {
  const text = question.value.trim()
  if (!text || !props.model || props.asking || props.busy) {
    return
  }
  emit('ask', text)
}
</script>

<template>
  <form class="question" data-testid="parrot-question" @submit.prevent="submit">
    <label class="q-label" for="parrot-question-input">{{ t('models.parrot.ask.label') }}</label>
    <div class="q-row">
      <input
        id="parrot-question-input"
        v-model="question"
        class="input q-input"
        type="text"
        :maxlength="PARROT_MAX_QUESTION"
        :placeholder="t('models.parrot.ask.placeholder')"
        :disabled="!model || asking"
        autocomplete="off"
        data-testid="parrot-question-input"
      />
      <button
        class="btn btn-secondary"
        type="submit"
        :disabled="!model || asking || busy || question.trim() === ''"
        data-testid="parrot-ask"
      >
        <span v-if="asking" class="spinner small"></span>
        {{ asking ? t('models.parrot.ask.asking') : t('models.parrot.ask.button') }}
      </button>
    </div>
    <p v-if="model" class="muted q-note" data-testid="parrot-ask-note">
      {{ t('models.parrot.ask.note', { model }) }}
    </p>
    <p v-else class="muted q-note" data-testid="parrot-ask-nobody">
      {{ t('models.parrot.ask.nobody') }}
    </p>

    <p v-if="error" class="banner banner-error" role="alert" data-testid="parrot-ask-error">
      {{ error }}
    </p>
    <div v-if="reply" class="reply" role="status" data-testid="parrot-reply">
      <p class="reply-text">{{ reply }}</p>
      <p v-if="answeredBy" class="muted reply-by" data-testid="parrot-answered-by">
        {{ t('models.parrot.ask.answeredBy', { model: answeredBy }) }}
      </p>
    </div>
  </form>
</template>

<style scoped>
.question {
  display: flex;
  flex-direction: column;
  gap: 0.45rem;
}
.q-label {
  font-size: 0.95rem;
  font-weight: 650;
}
.q-row {
  display: flex;
  gap: 0.5rem;
}
.q-input {
  flex: 1;
  min-width: 0;
}
.q-row .btn {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
  white-space: nowrap;
}
.spinner.small {
  width: 11px;
  height: 11px;
}
.q-note {
  margin: 0;
  font-size: 0.8rem;
}
.question > .banner {
  margin: 0;
}
.reply {
  padding: 0.7rem 0.9rem;
  border: 1px solid var(--border);
  border-left: 3px solid var(--accent);
  border-radius: var(--radius-sm);
  background: var(--bg-elevated);
}
.reply-text {
  margin: 0;
  font-size: 0.88rem;
  line-height: 1.5;
  white-space: pre-line;
}
.reply-by {
  margin: 0.45rem 0 0;
  font-size: 0.78rem;
}
</style>
