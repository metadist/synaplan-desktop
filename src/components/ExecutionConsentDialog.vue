<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * Asked once, before a skill turn may run programs. "Allow" is remembered,
 * "not now" runs the turn without programs, and Escape or a click beside the
 * card sends nothing.
 */
const emit = defineEmits<{
  (e: 'answer', allow: boolean): void
  (e: 'dismiss'): void
}>()

const { t } = useI18n()
const declineRef = ref<HTMLButtonElement | null>(null)

// The safe choice holds focus so Enter can never grant consent by accident.
onMounted(() => declineRef.value?.focus())
</script>

<template>
  <div
    class="consent-overlay"
    role="dialog"
    aria-modal="true"
    aria-labelledby="chat-consent-title"
    aria-describedby="chat-consent-body"
    data-testid="chat-consent"
    @click.self="emit('dismiss')"
    @keydown.esc.stop="emit('dismiss')"
  >
    <div class="consent-card">
      <div class="consent-icon" aria-hidden="true">🔒</div>
      <h2 id="chat-consent-title" class="consent-title">{{ t('chat.consentTitle') }}</h2>
      <p id="chat-consent-body" class="consent-body">{{ t('chat.consentBody') }}</p>
      <ul class="consent-points">
        <li>{{ t('chat.consentPoint1') }}</li>
        <li>{{ t('chat.consentPoint2') }}</li>
        <li>{{ t('chat.consentPoint3') }}</li>
      </ul>
      <div class="consent-actions">
        <button
          ref="declineRef"
          class="btn btn-ghost"
          type="button"
          data-testid="chat-consent-not-now"
          @click="emit('answer', false)"
        >
          {{ t('chat.consentNotNow') }}
        </button>
        <button
          class="btn btn-primary"
          type="button"
          data-testid="chat-consent-allow"
          @click="emit('answer', true)"
        >
          {{ t('chat.consentAllow') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.consent-overlay {
  position: absolute;
  inset: 0;
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  backdrop-filter: blur(3px);
  display: grid;
  place-items: center;
  padding: 1.5rem;
  z-index: 20;
}

.consent-card {
  max-width: 420px;
  width: 100%;
  background: var(--bg-card);
  border: 1px solid var(--border);
  border-radius: calc(var(--radius) * 1.4);
  padding: 1.6rem;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.28);
  text-align: center;
}

.consent-icon {
  font-size: 2rem;
}

.consent-title {
  margin: 0.5rem 0 0.4rem;
  font-size: 1.15rem;
}

.consent-body {
  margin: 0 0 0.9rem;
  color: var(--txt-secondary);
  font-size: 0.9rem;
}

.consent-points {
  text-align: left;
  margin: 0 0 1.2rem;
  padding-left: 1.1rem;
  font-size: 0.85rem;
  color: var(--txt-secondary);
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
}

.consent-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.6rem;
}
</style>
