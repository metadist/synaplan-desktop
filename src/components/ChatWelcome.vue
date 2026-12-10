<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ChatStarters from '@/components/ChatStarters.vue'

/** The first thing an empty project chat shows: what a person can do here. */
defineProps<{
  projectLabel: string
  agentMode: boolean
  researchAvailable?: boolean
  /** What the project is for; `null` when it does not say. */
  purpose?: string | null
}>()

const emit = defineEmits<{
  focusComposer: []
  addFiles: []
  newNote: []
  research: []
  /** An idea to start with, for the composer. */
  starter: [text: string]
  /** The person said what the project is for; `''` takes it back. */
  purpose: [purpose: string]
}>()

const { t } = useI18n()
</script>

<template>
  <div class="welcome" data-testid="chat-welcome">
    <div class="welcome-emoji" aria-hidden="true">👋</div>
    <h2 class="welcome-title">
      {{ t('chat.welcomeTitle', { name: projectLabel }) }}
    </h2>
    <p class="muted welcome-lead">
      {{ agentMode ? t('chat.emptySkills') : t('chat.welcomeLead') }}
    </p>
    <div class="welcome-actions">
      <button
        class="welcome-card"
        type="button"
        data-testid="welcome-ask"
        @click="emit('focusComposer')"
      >
        <span class="welcome-card-icon" aria-hidden="true">💬</span>
        <span class="welcome-card-title">{{ t('chat.welcomeAsk') }}</span>
        <span class="welcome-card-lead muted">{{ t('chat.welcomeAskLead') }}</span>
      </button>
      <button
        class="welcome-card"
        type="button"
        data-testid="welcome-files"
        @click="emit('addFiles')"
      >
        <span class="welcome-card-icon" aria-hidden="true">📎</span>
        <span class="welcome-card-title">{{ t('chat.welcomeFiles') }}</span>
        <span class="welcome-card-lead muted">{{ t('chat.welcomeFilesLead') }}</span>
      </button>
      <button
        class="welcome-card"
        type="button"
        data-testid="welcome-note"
        @click="emit('newNote')"
      >
        <span class="welcome-card-icon" aria-hidden="true">📝</span>
        <span class="welcome-card-title">{{ t('chat.welcomeNote') }}</span>
        <span class="welcome-card-lead muted">{{ t('chat.welcomeNoteLead') }}</span>
      </button>
      <button
        v-if="researchAvailable"
        class="welcome-card"
        type="button"
        data-testid="welcome-research"
        @click="emit('research')"
      >
        <span class="welcome-card-icon" aria-hidden="true">🔎</span>
        <span class="welcome-card-title">{{ t('research.tile') }}</span>
        <span class="welcome-card-lead muted">{{ t('research.tileLead') }}</span>
      </button>
    </div>
    <ChatStarters
      :purpose="purpose"
      @starter="emit('starter', $event)"
      @purpose="emit('purpose', $event)"
    />
    <p class="muted welcome-foot">{{ t('chat.welcomeFoot') }}</p>
  </div>
</template>

<style scoped>
/* ---- welcome card for an empty project chat ---- */
.welcome {
  margin: auto;
  max-width: 620px;
  width: 100%;
  text-align: center;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.5rem;
}

.welcome-emoji {
  font-size: 2.2rem;
}

.welcome-title {
  font-size: 1.3rem;
}

.welcome-lead {
  margin: 0;
  max-width: 440px;
}

.welcome-actions {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr));
  gap: 0.7rem;
  width: 100%;
  margin-top: 0.8rem;
}

.welcome-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.3rem;
  padding: 1rem 0.8rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  cursor: pointer;
  box-shadow: var(--shadow);
  transition:
    border-color 0.12s ease,
    transform 0.12s ease;
}

.welcome-card:hover {
  border-color: var(--accent);
  transform: translateY(-2px);
}

.welcome-card-icon {
  font-size: 1.6rem;
}

.welcome-card-title {
  font-weight: 650;
  font-size: 0.92rem;
  text-align: center;
  overflow-wrap: anywhere;
}

.welcome-card-lead {
  font-size: 0.78rem;
  text-align: center;
  overflow-wrap: anywhere;
}

.welcome-foot {
  margin: 0.8rem 0 0;
  font-size: 0.78rem;
}

@container (max-width: 420px) {
  .welcome-actions {
    grid-template-columns: 1fr;
  }
}
</style>
