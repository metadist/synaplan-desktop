import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import type { CatalogEntry, SpeedFigures } from '@/services/tauri'
import ModelCard from '@/components/ModelCard.vue'

function entry(facts: Partial<CatalogEntry> = {}): CatalogEntry {
  return {
    id: 'acme:careful:chat',
    providerId: 'careful',
    service: 'acme',
    name: 'Careful',
    available: true,
    unavailableReason: null,
    ...facts,
  }
}

interface Props {
  entry: CatalogEntry
  showSpeed?: boolean
  speed?: SpeedFigures | null
}

function factory(props: Props, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(ModelCard, { props, global: { plugins: [i18n] } })
}

const full = entry({
  description: 'Careful with long documents.',
  quality: 9,
  priceKnown: true,
  priceIn: 3,
  priceOut: 15,
  priceInUnit: 'per1M',
  priceOutUnit: 'per1M',
  country: 'DE',
  features: ['reasoning', 'vision'],
  contextWindow: 200_000,
  effortLevels: ['low', 'high'],
})

describe('ModelCard', () => {
  it('says where a model runs, what it costs and how good it is', () => {
    const wrapper = factory({ entry: full })

    expect(wrapper.text()).toContain('Careful with long documents.')
    expect(wrapper.get('[data-testid="fact-place"]').text()).toBe('Where it runsGermany')
    const cost = wrapper.get('[data-testid="fact-cost"]').text()
    expect(cost).toContain('Medium')
    expect(cost).toContain('about $0.03 to read ten pages and write one')
    expect(wrapper.get('[data-testid="fact-quality"]').text()).toContain('9 of 10')
    expect(wrapper.get('[data-testid="ability-thinks"]').text()).toBe('Thinks before it answers')
    expect(wrapper.get('[data-testid="ability-images"]').text()).toBe('Reads images')
    expect(wrapper.get('[data-testid="ability-pages"]').text()).toBe(
      'Holds about 300 pages at once',
    )
    // Speed belongs to Chat models only and is asked for by the caller.
    expect(wrapper.find('[data-testid="fact-speed"]').exists()).toBe(false)
  })

  it('writes the same facts in German', () => {
    const wrapper = factory({ entry: full }, 'de')

    expect(wrapper.get('[data-testid="fact-place"]').text()).toBe('StandortDeutschland')
    expect(wrapper.get('[data-testid="fact-cost"]').text()).toContain('Mittel')
    expect(wrapper.get('[data-testid="fact-quality"]').text()).toContain('9 von 10')
  })

  it('reads "not published" for each fact the workspace does not send', () => {
    const wrapper = factory({ entry: entry({ description: 'Only a description.' }) })

    expect(wrapper.get('[data-testid="fact-place"]').text()).toBe('Where it runsNot published')
    expect(wrapper.get('[data-testid="fact-cost"]').text()).toBe('CostNot published')
    expect(wrapper.get('[data-testid="fact-quality"]').text()).toBe('QualityNot published')
    expect(wrapper.find('.abilities').exists()).toBe(false)
  })

  it('names own machines, with the country when the workspace gives one', () => {
    expect(
      factory({ entry: entry({ local: true }) })
        .get('[data-testid="fact-place"]')
        .text(),
    ).toBe("Where it runsOn your workspace's own machines")
    expect(
      factory({ entry: entry({ local: true, country: 'FR' }) })
        .get('[data-testid="fact-place"]')
        .text(),
    ).toBe("Where it runsOn your workspace's own machines, France")
  })

  it('tells free, very cheap, unpriced and otherwise-priced models apart', () => {
    const perMillion = { priceKnown: true, priceInUnit: 'per1M', priceOutUnit: 'per1M' }
    const costOf = (facts: Partial<CatalogEntry>) =>
      factory({ entry: entry(facts) })
        .get('[data-testid="fact-cost"]')
        .text()

    expect(costOf({ ...perMillion, priceIn: 0, priceOut: 0 })).toBe('CostFree')
    const cheap = costOf({ ...perMillion, priceIn: 0.15, priceOut: 0.6 })
    expect(cheap).toContain('Low')
    expect(cheap).toContain('less than $0.01 to read ten pages and write one')
    expect(costOf({ ...perMillion, priceIn: 15, priceOut: 75 })).toContain('High')
    expect(costOf({ priceKnown: false })).toBe('CostNo price published')
    expect(
      costOf({
        priceKnown: true,
        priceIn: 0,
        priceOut: 0.04,
        priceInUnit: 'perImage',
        priceOutUnit: 'perImage',
      }),
    ).toBe('CostNot priced by the amount of text')
    // A price with an amount or a unit missing was not published in full.
    // That is no other unit: the card does not claim one.
    expect(costOf({ ...perMillion, priceIn: 3 })).toBe('CostNo price published')
    expect(costOf({ priceKnown: true, priceIn: 3, priceOut: 15 })).toBe('CostNo price published')
    expect(costOf({ priceKnown: true })).toBe('CostNo price published')
  })

  it('shows the speed measured on this computer, and says when there is none yet', () => {
    const measured = factory({
      entry: full,
      showSpeed: true,
      speed: { firstWordMs: 840, wordsPerSecond: 45.4, turns: 12 },
    })
    const line = measured.get('[data-testid="fact-speed"]').text()
    expect(line).toContain('Fast')
    expect(line).toContain('about 45 words a second, first word after 0.8 s')
    expect(line).toContain('from 12 answers on this computer')

    const slow = factory({
      entry: full,
      showSpeed: true,
      speed: { firstWordMs: 4200, wordsPerSecond: 6.25, turns: 1 },
    })
    const slowLine = slow.get('[data-testid="fact-speed"]').text()
    expect(slowLine).toContain('Slow')
    expect(slowLine).toContain('about 6.3 words a second, first word after 4.2 s')
    expect(slowLine).toContain('from 1 answer on this computer')

    const none = factory({ entry: full, showSpeed: true, speed: null })
    expect(none.get('[data-testid="fact-speed"]').text()).toBe(
      'Speed hereNot measured yet. It shows after an answer in Chat on this computer.',
    )
  })
})
