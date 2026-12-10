<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ModelCatalog, Project } from '@/services/tauri'
import { PARROT_QUESTIONS, useParrot, type ParrotQuestionKey } from '@/composables/useParrot'
import ParrotQuestion from '@/components/parrot/ParrotQuestion.vue'
import ParrotTeam from '@/components/parrot/ParrotTeam.vue'
import birdDark from '@/assets/single_bird-dark.svg'
import birdLight from '@/assets/single_bird-light.svg'

/**
 * "Help me choose": the model consultant of the Models screen. Three
 * questions anyone can answer give a team of models with the reason for each
 * one; a question in the person's own words is answered by a model. It
 * recommends and explains. The project changes only with "Use this team".
 */
const props = defineProps<{
  project: Project | null
  catalog: ModelCatalog | null
  open: boolean
}>()

const emit = defineEmits<{ 'update:open': [open: boolean] }>()

const { t } = useI18n()

const parrot = useParrot({
  project: computed(() => props.project),
  catalog: computed(() => props.catalog),
})

const QUESTIONS: ParrotQuestionKey[] = ['work', 'place', 'priority']
// An answer is taken on `click` as well as on `change`: a click on the choice
// that is already set changes nothing, and still is the person's answer.

// The team is worked out when the help is opened, not for every visit of the screen.
watch(
  () => props.open,
  (open) => {
    if (open && !parrot.advice.value && !parrot.loading.value) {
      void parrot.load()
    }
  },
  { immediate: true },
)
</script>

<template>
  <section class="card parrot" :class="{ open }" data-testid="parrot">
    <header class="parrot-head">
      <picture class="bird" aria-hidden="true">
        <source media="(prefers-color-scheme: dark)" :srcset="birdLight" />
        <img :src="birdDark" alt="" width="30" height="36" />
      </picture>
      <div class="head-text">
        <h2 class="parrot-title">{{ t('models.parrot.title') }}</h2>
        <p class="muted parrot-lead">{{ t('models.parrot.lead') }}</p>
      </div>
      <button
        class="btn"
        :class="open ? 'btn-ghost' : 'btn-primary'"
        type="button"
        :aria-expanded="open"
        aria-controls="parrot-body"
        data-testid="parrot-toggle"
        @click="emit('update:open', !open)"
      >
        {{ open ? t('common.close') : t('models.parrot.start') }}
      </button>
    </header>

    <div v-if="open" id="parrot-body" class="parrot-body">
      <div class="questions">
        <fieldset v-for="q in QUESTIONS" :key="q" class="q" :data-testid="`parrot-q-${q}`">
          <legend>{{ t(`models.parrot.${q}.question`) }}</legend>
          <div class="choices">
            <label
              v-for="value in PARROT_QUESTIONS[q]"
              :key="value"
              class="choice"
              :class="{ on: parrot.answers.value[q] === value }"
            >
              <input
                type="radio"
                :name="`parrot-${q}`"
                :value="value"
                :checked="parrot.answers.value[q] === value"
                :data-testid="`parrot-${q}-${value}`"
                @click="parrot.answer(q, value)"
                @change="parrot.answer(q, value)"
              />
              {{ t(`models.parrot.${q}.${value}`) }}
            </label>
          </div>
        </fieldset>
      </div>

      <ParrotTeam
        :advice="parrot.advice.value"
        :models="project?.models ?? null"
        :name-of="parrot.nameOf"
        :loading="parrot.loading.value"
        :error="parrot.error.value"
        :busy="parrot.saving.value"
        :apply-error="parrot.applyError.value"
        :can-apply="parrot.canApply.value"
        :can-undo="parrot.canUndo.value"
        :same-as-now="parrot.sameAsNow.value"
        @apply="parrot.apply()"
        @undo="parrot.undo()"
        @retry="parrot.load()"
      />

      <ParrotQuestion
        v-if="parrot.advice.value"
        :model="parrot.askedModel.value"
        :asking="parrot.asking.value"
        :busy="parrot.loading.value"
        :reply="parrot.advice.value.reply"
        :answered-by="parrot.advice.value.answeredBy"
        :error="parrot.askError.value"
        @ask="parrot.ask($event)"
      />
    </div>
  </section>
</template>

<style scoped>
.parrot {
  margin-bottom: 1rem;
  padding: 0.9rem 1.1rem;
}
.parrot.open {
  border-color: var(--border-strong);
}
.parrot-head {
  display: flex;
  align-items: center;
  gap: 0.9rem;
}
.bird {
  display: flex;
  flex-shrink: 0;
}
.head-text {
  flex: 1;
  min-width: 0;
}
.parrot-title {
  margin: 0;
  font-size: 1.02rem;
}
.parrot-lead {
  margin: 0.15rem 0 0;
  font-size: 0.84rem;
}
.parrot-body {
  display: flex;
  flex-direction: column;
  gap: 1.1rem;
  margin-top: 1rem;
  padding-top: 1rem;
  border-top: 1px solid var(--border);
}
.questions {
  display: flex;
  flex-direction: column;
  gap: 0.8rem;
}
.q {
  margin: 0;
  padding: 0;
  border: 0;
  min-width: 0;
}
.q legend {
  padding: 0;
  margin-bottom: 0.35rem;
  font-size: 0.88rem;
  font-weight: 650;
}
.choices {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
}
.choice {
  position: relative;
  padding: 0.3rem 0.8rem;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--bg-card);
  font-size: 0.84rem;
  font-weight: 600;
  cursor: pointer;
}
.choice:hover {
  border-color: var(--accent);
}
.choice.on {
  border-color: transparent;
  background: var(--btn-solid);
  color: var(--btn-solid-text);
}
/* The radio itself is not drawn; the label is the control, and it shows the
   keyboard focus of its radio. */
.choice input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}
.choice:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
@media (max-width: 560px) {
  .parrot-head {
    flex-wrap: wrap;
  }
}
</style>
