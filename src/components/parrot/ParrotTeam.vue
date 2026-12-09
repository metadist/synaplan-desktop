<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ModelSlot, ParrotAdvice, ProjectModels } from '@/services/tauri'

/**
 * The team the consultant recommends: one model for each use, and why. A use
 * where nothing fits the answers is named as such, never filled with
 * something else. The button is the only way the team reaches the project.
 */
const props = defineProps<{
  advice: ParrotAdvice | null
  /** What the project uses now, to mark the picks it already holds. */
  models: ProjectModels | null
  nameOf: (slot: ModelSlot, id: string) => string
  loading: boolean
  error: string
  /** A save of the project's models is running, here or elsewhere on the screen. */
  busy: boolean
  applyError: string
  canApply: boolean
  canUndo: boolean
  sameAsNow: boolean
}>()

const emit = defineEmits<{ apply: []; undo: []; retry: [] }>()

const { t } = useI18n()

const picks = computed(() => props.advice?.picks ?? [])
const unfilled = computed(() => props.advice?.unfilled ?? [])
const withoutPlace = computed(() => props.advice?.withoutPlace ?? 0)

function inUse(slot: ModelSlot, id: string): boolean {
  return props.models?.[slot] === id
}
</script>

<template>
  <div class="team" data-testid="parrot-team" :aria-busy="loading">
    <h3 class="team-title">{{ t('models.parrot.team.title') }}</h3>

    <p v-if="error" class="banner banner-error" role="alert" data-testid="parrot-error">
      {{ t('models.parrot.team.failed') }} {{ error }}
      <button class="btn-link" type="button" @click="emit('retry')">
        {{ t('models.retry') }}
      </button>
    </p>
    <p v-else-if="!advice && loading" class="muted">
      <span class="spinner small"></span> {{ t('models.parrot.team.loading') }}
    </p>

    <template v-if="advice">
      <p v-if="picks.length === 0" class="banner banner-warn" data-testid="parrot-none">
        {{ t('models.parrot.team.none') }}
      </p>

      <ul v-if="picks.length || unfilled.length" class="picks">
        <li
          v-for="pick in picks"
          :key="pick.slot"
          class="pick"
          :data-testid="`parrot-pick-${pick.slot}`"
        >
          <span class="use">{{ t(`models.slots.${pick.slot}.label`) }}</span>
          <span class="what">
            <span class="model">{{ nameOf(pick.slot, pick.id) }}</span>
            <span v-if="inUse(pick.slot, pick.id)" class="in-use">
              ✓ {{ t('models.parrot.team.inUse') }}
            </span>
            <span class="reasons">
              <span v-for="reason in pick.reasons" :key="reason" class="reason">
                {{ t(`models.parrot.reason.${reason}`) }}
              </span>
            </span>
          </span>
        </li>
        <li
          v-for="slot in unfilled"
          :key="slot"
          class="pick unfilled"
          :data-testid="`parrot-unfilled-${slot}`"
        >
          <span class="use">{{ t(`models.slots.${slot}.label`) }}</span>
          <span class="what muted">{{ t('models.parrot.team.unfilled') }}</span>
        </li>
      </ul>

      <p v-if="picks.length && advice.effort" class="level" data-testid="parrot-level">
        {{
          t('models.parrot.team.level', {
            level: t(`chat.thinking.levels.${advice.effort}`),
          })
        }}
      </p>
      <p v-if="withoutPlace > 0" class="muted note" data-testid="parrot-without-place">
        {{ t('models.parrot.team.withoutPlace', { count: withoutPlace }, withoutPlace) }}
      </p>
    </template>

    <!-- Undo and what a save answered do not hang on a team being shown: a
         team that could not be worked out again leaves both in reach. -->
    <p v-if="applyError" class="banner banner-error" role="alert" data-testid="parrot-apply-error">
      {{ applyError }}
    </p>
    <div v-if="advice || canUndo" class="actions">
      <button
        v-if="advice"
        class="btn btn-primary"
        type="button"
        :disabled="!canApply"
        data-testid="parrot-apply"
        @click="emit('apply')"
      >
        {{ t('models.parrot.team.use') }}
      </button>
      <button
        v-if="canUndo"
        class="btn btn-ghost"
        type="button"
        :disabled="busy"
        data-testid="parrot-undo"
        @click="emit('undo')"
      >
        {{ t('models.parrot.team.undo') }}
      </button>
      <span v-if="sameAsNow" class="muted same" role="status" data-testid="parrot-same">
        ✓ {{ t('models.parrot.team.same') }}
      </span>
      <span v-else-if="picks.length" class="muted same">
        {{ t('models.parrot.team.nothingYet') }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.team {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
}
.team-title {
  margin: 0;
  font-size: 0.95rem;
}
.team > p {
  margin: 0;
}
.picks {
  display: flex;
  flex-direction: column;
  margin: 0;
  padding: 0;
  list-style: none;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--bg-card);
}
.pick {
  display: grid;
  grid-template-columns: minmax(8rem, 11rem) 1fr;
  gap: 0.2rem 0.9rem;
  padding: 0.55rem 0.8rem;
  font-size: 0.86rem;
}
.pick + .pick {
  border-top: 1px solid var(--border);
}
.use {
  color: var(--txt-secondary);
}
.what {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0.3rem 0.6rem;
  min-width: 0;
}
.model {
  font-weight: 650;
}
.in-use {
  color: var(--ok);
  font-size: 0.78rem;
  font-weight: 600;
}
.reasons {
  display: flex;
  flex-wrap: wrap;
  gap: 0.3rem;
  flex-basis: 100%;
}
.reason {
  padding: 0.1rem 0.55rem;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--bg-elevated);
  font-size: 0.76rem;
}
.level {
  font-size: 0.86rem;
}
.note,
.same {
  font-size: 0.8rem;
}
.spinner.small {
  width: 11px;
  height: 11px;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.6rem;
}
@media (max-width: 560px) {
  .pick {
    grid-template-columns: 1fr;
  }
}
</style>
