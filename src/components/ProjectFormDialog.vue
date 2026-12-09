<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Project } from '@/services/tauri'
import { useDictationLanguages } from '@/composables/useDictationLanguages'
import { useProjectName } from '@/composables/useProjectName'
import { NO_PURPOSE_ICON, PURPOSES, PURPOSE_ICONS, purposeOf } from '@/lib/purposes'

/**
 * Create or rename a project. Rename only changes the display name; the folder
 * name and the knowledge folder stay the same (the copy says so). Both ask
 * what the project is for: the empty chat and the model consultant start
 * from the answer.
 */
const props = defineProps<{
  mode: 'create' | 'rename'
  /** Project being renamed (rename) or the one models may be copied from (create). */
  project: Project | null
  busy: boolean
  error: string
}>()

const emit = defineEmits<{
  cancel: []
  submit: [
    payload: {
      name: string
      dictationLanguage: string
      copyModelsFrom: string | null
      /** One of the purposes, or `''` for none. */
      purpose: string
    },
  ]
}>()

const { t } = useI18n()
const languages = useDictationLanguages()
const projectName = useProjectName()

const name = ref(props.mode === 'rename' ? (props.project?.name ?? '') : '')
const language = ref(
  props.mode === 'rename'
    ? // An older project may hold '' — show it as auto-detect, never blank.
      props.project?.dictationLanguage || languages.defaultCode.value
    : languages.defaultCode.value,
)
const sourceHasModels = computed(() => {
  const m = props.project?.models
  return !!m && Object.values(m).some((v) => typeof v === 'string' && v.length > 0)
})
const copyModels = ref(sourceHasModels.value)
/** A new project does not say what it is for until the person does. */
const purpose = ref<string>(
  props.mode === 'rename' ? (purposeOf(props.project?.purpose) ?? '') : '',
)
const purposeChoices = [
  ...PURPOSES.map((value) => ({ value: value as string, icon: PURPOSE_ICONS[value] })),
  { value: '', icon: NO_PURPOSE_ICON },
]
const nameInput = ref<HTMLInputElement | null>(null)

const canSubmit = computed(() => name.value.trim().length > 0 && !props.busy)
const title = computed(() =>
  props.mode === 'create'
    ? t('projects.createTitle')
    : t('projects.renameTitle', { name: projectName(props.project) }),
)

onMounted(() => nameInput.value?.focus())

function submit(): void {
  if (!canSubmit.value) {
    return
  }
  emit('submit', {
    name: name.value.trim(),
    dictationLanguage: language.value,
    copyModelsFrom:
      props.mode === 'create' && copyModels.value && props.project ? props.project.id : null,
    purpose: purpose.value,
  })
}
</script>

<template>
  <div class="consent-overlay" role="dialog" aria-modal="true" @click.self="emit('cancel')">
    <form class="consent-card" @submit.prevent="submit">
      <h2 class="consent-title">{{ title }}</h2>
      <p class="consent-body">
        {{ mode === 'create' ? t('projects.createBody') : t('projects.renameBody') }}
      </p>

      <label class="field">
        <span class="label">{{ t('projects.nameLabel') }}</span>
        <input
          ref="nameInput"
          v-model="name"
          class="input"
          type="text"
          maxlength="120"
          :placeholder="t('projects.namePlaceholder')"
          data-testid="project-name"
        />
      </label>

      <label class="field">
        <span class="label">{{ t('projects.dictationLanguage') }}</span>
        <select v-model="language" class="input" data-testid="project-language">
          <option v-for="opt in languages.optionsWithAuto.value" :key="opt.code" :value="opt.code">
            {{ opt.label }}
          </option>
        </select>
        <span class="hint">{{ t('projects.dictationLanguageHint') }}</span>
      </label>

      <fieldset class="purpose" data-testid="project-purpose">
        <legend class="label">{{ t('projects.purposeLabel') }}</legend>
        <div class="purpose-choices">
          <label
            v-for="choice in purposeChoices"
            :key="choice.value"
            class="purpose-choice"
            :class="{ on: purpose === choice.value }"
          >
            <input
              v-model="purpose"
              class="purpose-radio"
              type="radio"
              name="project-purpose"
              :value="choice.value"
              :data-testid="`project-purpose-${choice.value || 'none'}`"
            />
            <span aria-hidden="true">{{ choice.icon }}</span>
            <span>{{ t(`projects.purposes.${choice.value || 'none'}`) }}</span>
          </label>
        </div>
        <span class="hint">{{ t('projects.purposeHint') }}</span>
      </fieldset>

      <label v-if="mode === 'create' && sourceHasModels" class="check">
        <input v-model="copyModels" type="checkbox" data-testid="project-copy-models" />
        <span>{{ t('projects.copyModels', { project: projectName(project) }) }}</span>
      </label>
      <p v-else-if="mode === 'create'" class="hint">{{ t('projects.modelsLater') }}</p>

      <p v-if="error" class="banner banner-error" role="alert">{{ error }}</p>

      <div class="consent-actions">
        <button class="btn btn-ghost" type="button" :disabled="busy" @click="emit('cancel')">
          {{ t('common.cancel') }}
        </button>
        <button
          class="btn btn-primary"
          type="submit"
          :disabled="!canSubmit"
          data-testid="project-submit"
        >
          {{ mode === 'create' ? t('projects.create') : t('projects.rename') }}
        </button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.consent-overlay {
  position: fixed;
  inset: 0;
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  backdrop-filter: blur(3px);
  display: grid;
  place-items: center;
  padding: 1.5rem;
  z-index: 30;
}

.consent-card {
  max-width: 440px;
  width: 100%;
  max-height: 90%;
  overflow-y: auto;
  background: var(--bg-card);
  border: 1px solid var(--border);
  border-radius: calc(var(--radius) * 1.4);
  padding: 1.6rem;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.28);
  margin: 0;
}

.consent-title {
  margin: 0 0 0.4rem;
  font-size: 1.15rem;
}

.consent-body {
  margin: 0 0 0.9rem;
  color: var(--txt-secondary);
  font-size: 0.9rem;
}

.hint {
  font-size: 0.78rem;
  color: var(--txt-secondary);
  line-height: 1.4;
}

.purpose {
  border: 0;
  padding: 0;
  margin: 0 0 0.9rem;
  min-width: 0;
}

.purpose legend {
  padding: 0;
  margin-bottom: 0.35rem;
}

.purpose-choices {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.4rem;
  margin-bottom: 0.35rem;
}

.purpose-choice {
  position: relative;
  display: flex;
  align-items: center;
  gap: 0.45rem;
  padding: 0.5rem 0.65rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
  font-size: 0.88rem;
  cursor: pointer;
  overflow-wrap: anywhere;
}

.purpose-choice.on {
  border-color: var(--accent);
  box-shadow: 0 0 0 1px var(--accent);
}

.purpose-choice:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

/* The card is the control: the radio stays for the keyboard and for a reader. */
.purpose-radio {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}

.check {
  display: flex;
  align-items: flex-start;
  gap: 0.5rem;
  margin: 0 0 0.9rem;
  font-size: 0.88rem;
}

.check input {
  margin-top: 0.2rem;
}

.banner {
  margin: 0 0 0.9rem;
}

.consent-actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
}
</style>
