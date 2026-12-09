<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * How long this project's Chat model thinks before it answers. Shown only for
 * a model that takes a level; the names come from the workspace's list for
 * that model, cheapest first. "Not set" leaves the choice to the workspace or
 * the provider.
 */
const props = defineProps<{
  /** The levels the model takes. Empty: the control is not shown. */
  levels: string[]
  /** The level of the project, or '' when none is set. */
  value: string
  /** The level a turn runs at when none is set, where the workspace picks one. */
  standard: string
  disabled: boolean
}>()

const emit = defineEmits<{ change: [level: string] }>()

const { t, te } = useI18n()

/** A stored level the model does not take is not sent, so it is not shown either. */
const shown = computed(() => (props.levels.includes(props.value) ? props.value : ''))

function levelName(level: string): string {
  const key = `chat.thinking.levels.${level}`
  return te(key) ? t(key) : level
}

const unsetLabel = computed(() =>
  props.standard
    ? t('chat.thinking.standard', { level: levelName(props.standard) })
    : t('chat.thinking.auto'),
)

function onChange(event: Event): void {
  const select = event.target as HTMLSelectElement
  const picked = select.value
  // The control shows the level the project holds, not the one just clicked:
  // it moves when the save went through, and stays where it was when not.
  select.value = shown.value
  emit('change', picked)
}
</script>

<template>
  <label
    v-if="levels.length"
    class="thinking"
    :class="{ set: shown !== '' }"
    :title="t('chat.thinking.hint')"
    data-testid="thinking-level"
  >
    <span class="thinking-label">{{ t('chat.thinking.label') }}</span>
    <select
      class="thinking-select"
      :value="shown"
      :disabled="disabled"
      data-testid="thinking-level-select"
      @change="onChange"
    >
      <option value="">{{ unsetLabel }}</option>
      <option v-for="level in levels" :key="level" :value="level">{{ levelName(level) }}</option>
    </select>
  </label>
</template>

<style scoped>
.thinking {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  min-height: 36px;
  padding: 0 0.3rem 0 0.7rem;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--bg-card);
  white-space: nowrap;
}
.thinking:hover {
  border-color: var(--accent);
}
.thinking.set {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.thinking-label {
  font-size: 0.8rem;
  font-weight: 650;
  color: var(--txt);
}
.thinking-select {
  max-width: 11rem;
  border: none;
  background: transparent;
  color: var(--txt);
  font: inherit;
  font-size: 0.8rem;
  cursor: pointer;
}
.thinking-select:disabled {
  cursor: default;
  opacity: 0.6;
}
</style>
