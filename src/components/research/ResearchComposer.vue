<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { researchMinutes as minutes, researchStartBlock } from '@/lib/researchRun'

// The question itself stays in the chat box. This is only the extra choices
// that open under that box while Research is on.
const props = defineProps<{
  question: string
  depth: string
  web: boolean
  files: boolean
  webAvailable: boolean
  filesReady: number
  depths: string[]
  thoroughBusy: boolean
  standardLeft: number | null
  thoroughLeft: number | null
}>()

const emit = defineEmits<{
  'update:depth': [value: string]
  'update:web': [value: boolean]
  'update:files': [value: boolean]
}>()

const { t } = useI18n()

const block = computed(() =>
  researchStartBlock({
    question: props.question,
    web: props.web,
    files: props.files,
    webAvailable: props.webAvailable,
    filesReady: props.filesReady,
    depth: props.depth,
    thoroughBusy: props.thoroughBusy,
    standardLeft: props.standardLeft,
    thoroughLeft: props.thoroughLeft,
  }),
)

const hint = computed(() =>
  block.value && block.value !== 'research.needQuestion' ? block.value : '',
)
</script>

<template>
  <div id="composer-research-options" class="research-extras" data-testid="research-composer">
    <p class="depth-label">{{ t('research.depthQuestion') }}</p>
    <div class="depths" role="radiogroup" :aria-label="t('research.depthQuestion')">
      <label v-for="item in depths" :key="item" class="depth">
        <input
          type="radio"
          name="research-depth"
          :value="item"
          :checked="depth === item"
          @change="emit('update:depth', item)"
        />
        {{ t(`research.depth.${item}`, { minutes: minutes(item) }) }}
      </label>
    </div>
    <p class="sources">{{ t('research.sources') }}</p>
    <div class="source-row">
      <label class="source">
        <input
          type="checkbox"
          :checked="web"
          :disabled="!webAvailable"
          @change="emit('update:web', ($event.target as HTMLInputElement).checked)"
        />
        {{ webAvailable ? t('research.web') : t('research.webUnavailable') }}
      </label>
      <label class="source">
        <input
          type="checkbox"
          :checked="files"
          :disabled="filesReady < 1"
          @change="emit('update:files', ($event.target as HTMLInputElement).checked)"
        />
        {{
          filesReady > 0
            ? t('research.files', { count: filesReady })
            : t('research.filesUnavailable')
        }}
      </label>
    </div>
    <p v-if="hint" class="hint" data-testid="research-start-hint">{{ t(hint) }}</p>
  </div>
</template>

<style scoped>
.research-extras {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 0.4rem;
  margin-top: 0.15rem;
  padding-top: 0.7rem;
  border-top: 1px solid var(--border);
}
.depth-label,
.sources {
  margin: 0;
  font-size: 0.78rem;
  font-weight: 650;
  color: var(--txt-secondary);
}
.depths,
.source-row {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem 1rem;
}
.depth,
.source {
  display: flex;
  align-items: flex-start;
  gap: 0.45rem;
  line-height: 1.4;
}
.hint {
  margin: 0;
  color: var(--txt-secondary);
}
</style>
