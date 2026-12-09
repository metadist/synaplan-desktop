<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CatalogEntry, SpeedFigures } from '@/services/tauri'
import {
  PRICE_LOW_BELOW,
  canThink,
  countryName,
  exampleCost,
  pagesAtOnce,
  placeOf,
  priceBand,
  pricedInAnotherUnit,
  readsImages,
  speedBand,
} from '@/lib/modelFacts'

/**
 * What the workspace publishes about one model, in plain words: where it
 * runs, what it costs, how good it is and, for a Chat model, how fast it
 * answered on this computer. A fact the workspace does not send reads "not
 * published"; the card never fills in a figure of its own.
 */
const props = withDefaults(
  defineProps<{
    entry: CatalogEntry
    /** Speed is measured for Chat models only; other uses show no speed line. */
    showSpeed?: boolean
    speed?: SpeedFigures | null
  }>(),
  { showSpeed: false, speed: null },
)

const { t, locale } = useI18n()

const place = computed(() => {
  const where = placeOf(props.entry)
  if (!where) {
    return ''
  }
  const country = where.country ? countryName(where.country, locale.value) : ''
  if (!where.local) {
    return country
  }
  return country ? t('models.facts.placeLocalIn', { country }) : t('models.facts.placeLocal')
})

function money(amount: number): string {
  return new Intl.NumberFormat(locale.value, {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(amount)
}

function number(value: number, digits: number): string {
  return new Intl.NumberFormat(locale.value, { maximumFractionDigits: digits }).format(value)
}

const cost = computed(() => {
  const band = priceBand(props.entry)
  const example = exampleCost(props.entry)
  if (band === null || example === null) {
    if (pricedInAnotherUnit(props.entry)) {
      return { label: t('models.facts.costOther'), detail: '' }
    }
    // No price, or one with an amount or a unit missing: nothing to tell.
    if (props.entry.priceKnown === true || props.entry.priceKnown === false) {
      return { label: t('models.facts.costNone'), detail: '' }
    }
    return null
  }
  if (band === 'free') {
    return { label: t('models.facts.costFree'), detail: '' }
  }
  const detail =
    example < PRICE_LOW_BELOW
      ? t('models.facts.costExampleBelow', { amount: money(PRICE_LOW_BELOW) })
      : t('models.facts.costExample', { amount: money(example) })
  return { label: t(`models.facts.costBand.${band}`), detail }
})

const quality = computed(() =>
  typeof props.entry.quality === 'number'
    ? t('models.facts.qualityOf', { score: number(props.entry.quality, 1) })
    : '',
)

const speedLine = computed(() => {
  const figures = props.speed
  if (!figures) {
    return null
  }
  return {
    label: t(`models.facts.speedBand.${speedBand(figures)}`),
    detail: t('models.facts.speedFigures', {
      words: number(figures.wordsPerSecond, figures.wordsPerSecond < 10 ? 1 : 0),
      seconds: number(figures.firstWordMs / 1000, 1),
    }),
    from: t('models.facts.speedFrom', { count: figures.turns }, figures.turns),
  }
})

const abilities = computed(() => {
  const list: { id: string; text: string }[] = []
  if (canThink(props.entry)) {
    list.push({ id: 'thinks', text: t('models.facts.thinks') })
  }
  if (readsImages(props.entry)) {
    list.push({ id: 'images', text: t('models.facts.images') })
  }
  const pages = pagesAtOnce(props.entry)
  if (pages !== null) {
    list.push({ id: 'pages', text: t('models.facts.pages', { count: number(pages, 0) }) })
  }
  return list
})
</script>

<template>
  <div class="model-card" data-testid="model-card">
    <p v-if="entry.description" class="description" lang="en">{{ entry.description }}</p>
    <dl class="facts">
      <div class="fact" data-testid="fact-place">
        <dt>{{ t('models.facts.place') }}</dt>
        <dd :class="{ unknown: !place }">{{ place || t('models.facts.unknown') }}</dd>
      </div>
      <div class="fact" data-testid="fact-cost">
        <dt>{{ t('models.facts.cost') }}</dt>
        <dd v-if="cost">
          <strong class="band">{{ cost.label }}</strong>
          <span v-if="cost.detail" class="detail"> · {{ cost.detail }}</span>
        </dd>
        <dd v-else class="unknown">{{ t('models.facts.unknown') }}</dd>
      </div>
      <div class="fact" data-testid="fact-quality">
        <dt>{{ t('models.facts.quality') }}</dt>
        <dd :class="{ unknown: !quality }">{{ quality || t('models.facts.unknown') }}</dd>
      </div>
      <div v-if="showSpeed" class="fact" data-testid="fact-speed">
        <dt>{{ t('models.facts.speed') }}</dt>
        <dd v-if="speedLine">
          <strong class="band">{{ speedLine.label }}</strong>
          <span class="detail"> · {{ speedLine.detail }}</span>
          <span class="detail from"> ({{ speedLine.from }})</span>
        </dd>
        <dd v-else class="unknown">{{ t('models.facts.speedNone') }}</dd>
      </div>
    </dl>
    <ul v-if="abilities.length" class="abilities">
      <li v-for="ability in abilities" :key="ability.id" :data-testid="`ability-${ability.id}`">
        {{ ability.text }}
      </li>
    </ul>
  </div>
</template>

<style scoped>
.model-card {
  display: flex;
  flex-direction: column;
  gap: 0.45rem;
  font-size: 0.82rem;
}
.description {
  margin: 0;
  color: var(--txt-secondary);
  line-height: 1.45;
}
.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.2rem 0.8rem;
  margin: 0;
}
.fact {
  display: contents;
}
dt {
  color: var(--txt-secondary);
}
dd {
  margin: 0;
  min-width: 0;
}
.band {
  font-weight: 650;
}
.detail {
  color: var(--txt-secondary);
}
.unknown {
  color: var(--txt-secondary);
  font-style: italic;
}
.abilities {
  display: flex;
  flex-wrap: wrap;
  gap: 0.35rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
.abilities li {
  padding: 0.12rem 0.55rem;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--bg-elevated);
  font-size: 0.76rem;
}
</style>
