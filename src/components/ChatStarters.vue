<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { NO_PURPOSE_ICON, PURPOSES, PURPOSE_ICONS, STARTERS, purposeOf } from '@/lib/purposes'

/**
 * Under the welcome of an empty chat: four ideas to start with, for what the
 * project is for. A project that does not say yet is asked right here. An
 * idea only fills the composer; the person completes and sends it.
 */
const props = defineProps<{
  /** What the project is for; `null` when it does not say. */
  purpose?: string | null
}>()

const emit = defineEmits<{
  /** The text of an idea, for the composer. */
  starter: [text: string]
  /** The person said what the project is for; `''` takes it back. */
  purpose: [purpose: string]
}>()

const { t } = useI18n()

const current = computed(() => purposeOf(props.purpose))
/** The person wants to say it anew. */
const choosing = ref(false)

watch(current, () => {
  choosing.value = false
})

function pick(purpose: string): void {
  choosing.value = false
  if (purpose !== (current.value ?? '')) {
    emit('purpose', purpose)
  }
}
</script>

<template>
  <section class="starters" data-testid="chat-starters">
    <template v-if="current && !choosing">
      <div class="starters-head">
        <h3 class="starters-title">{{ t('chat.starters.title') }}</h3>
        <span class="starters-for" data-testid="starters-purpose">
          <span aria-hidden="true">{{ PURPOSE_ICONS[current] }}</span>
          {{ t(`projects.purposes.${current}`) }}
        </span>
        <button
          class="btn-link"
          type="button"
          data-testid="starters-change"
          @click="choosing = true"
        >
          {{ t('chat.starters.change') }}
        </button>
      </div>
      <div class="starters-grid">
        <button
          v-for="n in STARTERS"
          :key="n"
          class="starter"
          type="button"
          :data-testid="`starter-${n}`"
          @click="emit('starter', t(`chat.starters.${current}.${n}.text`))"
        >
          <span class="starter-title">{{ t(`chat.starters.${current}.${n}.title`) }}</span>
          <span class="starter-text muted">{{ t(`chat.starters.${current}.${n}.text`) }}</span>
        </button>
      </div>
      <p class="muted starters-foot">{{ t('chat.starters.foot') }}</p>
    </template>

    <template v-else>
      <h3 class="starters-title">{{ t('projects.purposeLabel') }}</h3>
      <p class="muted starters-foot">{{ t('chat.starters.pickLead') }}</p>
      <div class="starters-pick" role="group" :aria-label="t('projects.purposeLabel')">
        <button
          v-for="purpose in PURPOSES"
          :key="purpose"
          class="pick"
          :class="{ on: purpose === current }"
          type="button"
          :aria-pressed="purpose === current"
          :data-testid="`starters-pick-${purpose}`"
          @click="pick(purpose)"
        >
          <span aria-hidden="true">{{ PURPOSE_ICONS[purpose] }}</span>
          {{ t(`projects.purposes.${purpose}`) }}
        </button>
        <button
          v-if="current"
          class="pick"
          type="button"
          aria-pressed="false"
          data-testid="starters-pick-none"
          @click="pick('')"
        >
          <span aria-hidden="true">{{ NO_PURPOSE_ICON }}</span>
          {{ t('projects.purposes.none') }}
        </button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.starters {
  width: 100%;
  margin-top: 1.1rem;
  padding-top: 1rem;
  border-top: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.5rem;
}

.starters-head {
  display: flex;
  align-items: baseline;
  justify-content: center;
  flex-wrap: wrap;
  gap: 0.2rem 0.7rem;
}

.starters-title {
  margin: 0;
  font-size: 0.98rem;
  font-weight: 650;
}

.starters-for {
  font-size: 0.82rem;
  color: var(--txt-secondary);
}

.starters-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.6rem;
  width: 100%;
}

.starter {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 0.75rem 0.85rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  text-align: start;
  cursor: pointer;
  transition: border-color 0.12s ease;
}

.starter:hover,
.pick:hover {
  border-color: var(--accent);
}

.starter-title {
  font-weight: 650;
  font-size: 0.9rem;
}

/* The start of what goes into the composer, two lines of it. */
.starter-text {
  font-size: 0.78rem;
  line-height: 1.4;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  overflow: hidden;
  overflow-wrap: anywhere;
}

.starters-foot {
  margin: 0;
  font-size: 0.78rem;
}

.starters-pick {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 0.5rem;
  margin-top: 0.2rem;
}

.pick {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
  padding: 0.45rem 0.9rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  font-size: 0.88rem;
  cursor: pointer;
  transition: border-color 0.12s ease;
}

.pick.on {
  border-color: var(--accent);
  box-shadow: 0 0 0 1px var(--accent);
}

@container (max-width: 420px) {
  .starters-grid {
    grid-template-columns: 1fr;
  }
}
</style>
