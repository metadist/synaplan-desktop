<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CatalogEntry, ModelSlot } from '@/services/tauri'
import {
  applyFilters,
  filtersFor,
  hasFacts,
  type ModelFilter,
  type SpeedByModel,
} from '@/lib/modelFacts'
import ModelCard from '@/components/ModelCard.vue'
import { useModalFocus } from '@/composables/useModalFocus'

/**
 * Compare the models the workspace offers for one use and pick one. The list
 * keeps the workspace's order (best first). A filter is offered only when the
 * published facts can feed it, so a workspace without facts shows none and
 * says why.
 */
const props = defineProps<{
  slotId: ModelSlot
  entries: CatalogEntry[]
  /** The catalog key in use, or ''. */
  value: string
  /** Measured speed by catalog key; only Chat models have one. */
  speed: SpeedByModel
  busy: boolean
}>()

const emit = defineEmits<{
  pick: [value: string]
  close: []
}>()

const { t } = useI18n()
const query = ref('')
const chosen = ref<ModelFilter[]>([])
const searchInput = ref<HTMLInputElement | null>(null)
const panel = ref<HTMLElement | null>(null)
// The picker covers the page: the keyboard stays in it until it is closed.
const modal = useModalFocus(panel, () => emit('close'))

const measuresSpeed = computed(() => props.slotId === 'chat')
const speedForFilters = computed<SpeedByModel>(() => (measuresSpeed.value ? props.speed : {}))
const offered = computed(() => filtersFor(props.entries, speedForFilters.value))
const anyFacts = computed(() => props.entries.some(hasFacts))

const shown = computed(() => {
  const needle = query.value.trim().toLowerCase()
  const named = needle
    ? props.entries.filter((entry) =>
        [entry.name, entry.providerId, entry.service].some((text) =>
          text.toLowerCase().includes(needle),
        ),
      )
    : props.entries
  return applyFilters(named, chosen.value, speedForFilters.value)
})

function toggle(filter: ModelFilter): void {
  chosen.value = chosen.value.includes(filter)
    ? chosen.value.filter((f) => f !== filter)
    : [...chosen.value, filter]
}

function showAll(): void {
  chosen.value = []
  query.value = ''
  searchInput.value?.focus()
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    emit('close')
    return
  }
  modal.onTab(event)
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
  searchInput.value?.focus()
})
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <Teleport to="body">
    <div
      class="picker-overlay"
      role="dialog"
      aria-modal="true"
      aria-labelledby="model-picker-title"
      data-testid="model-picker"
      @click.self="emit('close')"
    >
      <div ref="panel" class="picker">
        <header class="picker-head">
          <h2 id="model-picker-title" class="picker-title">
            {{ t('models.picker.title', { use: t(`models.slots.${slotId}.label`) }) }}
          </h2>
          <button
            class="btn btn-ghost"
            type="button"
            data-testid="model-picker-close"
            @click="emit('close')"
          >
            {{ t('common.close') }}
          </button>
        </header>

        <div class="controls">
          <input
            ref="searchInput"
            v-model="query"
            class="input search"
            type="search"
            :placeholder="t('models.picker.search')"
            :aria-label="t('models.picker.search')"
            data-testid="model-picker-search"
          />
          <div
            v-if="offered.length"
            class="chips"
            role="group"
            :aria-label="t('models.picker.filters')"
          >
            <span class="muted chips-label">{{ t('models.picker.filters') }}</span>
            <button
              v-for="filter in offered"
              :key="filter"
              class="chip"
              :class="{ on: chosen.includes(filter) }"
              type="button"
              :aria-pressed="chosen.includes(filter)"
              :title="t(`models.picker.filterHint.${filter}`)"
              :data-testid="`model-filter-${filter}`"
              @click="toggle(filter)"
            >
              {{ t(`models.picker.filter.${filter}`) }}
            </button>
          </div>
        </div>

        <p v-if="!anyFacts" class="banner banner-warn" data-testid="model-picker-nofacts">
          {{ t('models.facts.missing') }}
        </p>
        <p class="muted count" data-testid="model-picker-count">
          {{ t('models.picker.count', { count: shown.length }, shown.length) }}
          <span v-if="shown.length > 1"> · {{ t('models.picker.order') }}</span>
        </p>

        <ul class="options">
          <li
            v-for="entry in shown"
            :key="entry.id"
            class="option"
            :class="{ current: entry.id === value, unavailable: !entry.available }"
            :data-testid="`model-option-${entry.id}`"
          >
            <div class="option-head">
              <div class="option-name">
                <h3>{{ entry.name || entry.providerId }}</h3>
                <span class="muted option-id">{{ entry.service }} · {{ entry.providerId }}</span>
              </div>
              <span v-if="entry.id === value" class="in-use" data-testid="model-in-use">
                ✓ {{ t('models.picker.current') }}
              </span>
              <button
                v-else
                class="btn btn-primary use"
                type="button"
                :disabled="busy || !entry.available"
                :aria-label="t('models.picker.useNamed', { model: entry.name || entry.providerId })"
                :data-testid="`model-use-${entry.id}`"
                @click="emit('pick', entry.id)"
              >
                {{ t('models.picker.use') }}
              </button>
            </div>
            <p v-if="!entry.available" class="reason">
              {{ entry.unavailableReason || t('models.notReady') }}
            </p>
            <ModelCard
              v-if="hasFacts(entry) || (measuresSpeed && speed[entry.id])"
              :entry="entry"
              :show-speed="measuresSpeed"
              :speed="speed[entry.id] ?? null"
            />
          </li>
        </ul>

        <p v-if="shown.length === 0" class="none" data-testid="model-picker-none">
          {{ t('models.picker.none') }}
          <button class="btn-link" type="button" data-testid="model-picker-all" @click="showAll">
            {{ t('models.picker.showAll') }}
          </button>
        </p>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.picker-overlay {
  position: fixed;
  inset: 0;
  z-index: 30;
  display: grid;
  place-items: center;
  padding: 1.5rem;
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  backdrop-filter: blur(3px);
}
.picker {
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
  width: min(760px, 100%);
  max-height: min(86vh, 900px);
  padding: 1.2rem 1.3rem;
  border: 1px solid var(--border);
  border-radius: calc(var(--radius) * 1.4);
  background: var(--bg-card);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.28);
}
.picker-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
}
.picker-title {
  margin: 0;
  font-size: 1.1rem;
}
.controls {
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.4rem;
}
.chips-label {
  font-size: 0.8rem;
}
.chip {
  padding: 0.25rem 0.7rem;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  font-size: 0.8rem;
  font-weight: 600;
  cursor: pointer;
}
.chip:hover {
  border-color: var(--accent);
}
.chip.on {
  border-color: transparent;
  background: var(--btn-solid);
  color: var(--btn-solid-text);
}
.count {
  margin: 0;
  font-size: 0.8rem;
}
.options {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  min-height: 0;
  margin: 0;
  padding: 0 0.2rem 0.2rem 0;
  overflow-y: auto;
  list-style: none;
}
.option {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.75rem 0.9rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
}
.option.current {
  border-color: var(--ok);
  background: color-mix(in srgb, var(--ok) 6%, var(--bg-card));
}
.option.unavailable {
  background: var(--bg-elevated);
}
.option-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.8rem;
}
.option-name {
  min-width: 0;
}
.option-name h3 {
  margin: 0;
  font-size: 0.98rem;
}
.option-id {
  font-size: 0.76rem;
}
.in-use {
  flex-shrink: 0;
  color: var(--ok);
  font-size: 0.82rem;
  font-weight: 650;
}
.use {
  flex-shrink: 0;
  padding: 0.4rem 0.8rem;
  font-size: 0.82rem;
}
.reason {
  margin: 0;
  color: var(--danger);
  font-size: 0.8rem;
}
.none {
  margin: 0;
  color: var(--txt-secondary);
  font-size: 0.88rem;
}
</style>
