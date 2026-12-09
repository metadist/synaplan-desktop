<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import { sourcesOf } from '@/lib/sources'

/** The sites an answer links to, numbered in the order the answer names them. */
const props = defineProps<{ content: string }>()
const emit = defineEmits<{ failed: [error: unknown] }>()

const { t } = useI18n()
const SHOWN = 8

const all = computed(() => sourcesOf(props.content))
const shown = computed(() => all.value.slice(0, SHOWN))
const more = computed(() => Math.max(0, all.value.length - SHOWN))

async function open(url: string): Promise<void> {
  try {
    await api.openUrl(url)
  } catch (error) {
    emit('failed', error)
  }
}
</script>

<template>
  <div v-if="shown.length" class="sources" data-testid="message-sources">
    <span class="sources-label muted">{{ t('chat.sources') }}</span>
    <button
      v-for="(source, at) in shown"
      :key="source.url"
      class="source"
      type="button"
      :title="source.url"
      :aria-label="t('chat.sourceOpen', { site: source.site })"
      :data-testid="`message-source-${at}`"
      @click="open(source.url)"
    >
      <span class="source-number" aria-hidden="true">{{ at + 1 }}</span>
      <span class="source-site">{{ source.site }}</span>
    </button>
    <span v-if="more > 0" class="muted sources-more">{{
      t('chat.sourcesMore', { count: more })
    }}</span>
  </div>
</template>

<style scoped>
.sources {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.35rem;
}

.sources-label,
.sources-more {
  font-size: 0.72rem;
}

.source {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  max-width: 100%;
  padding: 0.15rem 0.55rem 0.15rem 0.2rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--bg-card);
  color: var(--txt);
  font: inherit;
  font-size: 0.76rem;
  cursor: pointer;
  transition: border-color 0.12s ease;
}

.source:hover,
.source:focus-visible {
  border-color: var(--accent);
}

.source-number {
  display: inline-grid;
  place-items: center;
  min-width: 1.2rem;
  height: 1.2rem;
  border-radius: 999px;
  background: var(--bg-elevated);
  color: var(--txt-secondary);
  font-size: 0.68rem;
  font-weight: 650;
}

.source-site {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
