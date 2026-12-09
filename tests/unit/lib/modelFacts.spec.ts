import { describe, expect, it } from 'vitest'
import type { CatalogEntry, SpeedFigures } from '@/services/tauri'
import {
  EUROPE,
  PRICE_HIGH_FROM,
  PRICE_LOW_BELOW,
  SPEED_FAST_FROM,
  SPEED_SLOW_BELOW,
  applyFilters,
  canThink,
  countryName,
  effortLevelsOf,
  exampleCost,
  pricedInAnotherUnit,
  filtersFor,
  hasFacts,
  inEurope,
  keptEffort,
  matchesFilter,
  onOwnMachines,
  pagesAtOnce,
  placeOf,
  priceBand,
  readsImages,
  speedBand,
} from '@/lib/modelFacts'

function entry(id: string, facts: Partial<CatalogEntry> = {}): CatalogEntry {
  const [service, providerId] = id.split(':')
  return { id, providerId, service, name: id, available: true, unavailableReason: null, ...facts }
}

/** A text model priced per one million, in and out. */
function priced(priceIn: number, priceOut: number): CatalogEntry {
  return entry('a:priced:chat', {
    priceKnown: true,
    priceIn,
    priceOut,
    priceInUnit: 'per1M',
    priceOutUnit: 'per1M',
  })
}

/** The price per million out that makes the example cost exactly `usd` when reading is free. */
function outPriceFor(usd: number): number {
  return (usd * 1_000_000) / 670
}

function speed(wordsPerSecond: number): SpeedFigures {
  return { firstWordMs: 800, wordsPerSecond, turns: 3 }
}

describe('where a model runs', () => {
  it('names a country, own machines, both, or nothing', () => {
    expect(placeOf(entry('a:b:chat', { country: 'DE' }))).toEqual({ local: false, country: 'DE' })
    expect(placeOf(entry('a:b:chat', { local: true }))).toEqual({ local: true, country: null })
    expect(placeOf(entry('a:b:chat', { local: true, country: 'FR' }))).toEqual({
      local: true,
      country: 'FR',
    })
    expect(placeOf(entry('a:b:chat'))).toBeNull()
    // "Not local" alone is no place.
    expect(placeOf(entry('a:b:chat', { local: false }))).toBeNull()
  })

  it('writes the country in the language of the window', () => {
    expect(countryName('DE', 'en')).toBe('Germany')
    expect(countryName('DE', 'de')).toBe('Deutschland')
    expect(countryName('EU', 'en')).toBe('European Union')
    // A code the names do not know, and a broken one, come back as they are.
    expect(countryName('not a code', 'en')).toBe('not a code')
  })
})

describe('the Europe and own-machines filters', () => {
  const germany = entry('a:de:chat', { country: 'DE' })
  const france = entry('a:fr:chat', { country: 'FR' })
  const union = entry('a:eu:chat', { country: 'EU' })
  const localInGermany = entry('a:local-de:chat', { local: true, country: 'DE' })
  const usa = entry('a:us:chat', { country: 'US' })
  const localInUsa = entry('a:local-us:chat', { local: true, country: 'US' })
  const localNowhere = entry('a:local:chat', { local: true })
  const noPlace = entry('a:none:chat')
  const all = [germany, france, union, localInGermany, usa, localInUsa, localNowhere, noPlace]

  it('Europe keeps DE, FR, EU and a local model whose row names one of them', () => {
    expect(all.filter(inEurope)).toEqual([germany, france, union, localInGermany])
  })

  it('Europe drops US, a local model in US, a local model without a country, and no place', () => {
    for (const dropped of [usa, localInUsa, localNowhere, noPlace]) {
      expect(inEurope(dropped)).toBe(false)
    }
  })

  it('Europe is the European Union and the European Economic Area, no more', () => {
    for (const code of ['AT', 'IE', 'PL', 'SE', 'IS', 'LI', 'NO', 'EU']) {
      expect(inEurope(entry('a:b:chat', { country: code }))).toBe(true)
    }
    // In Europe on the map, outside the list: the card names the country instead.
    for (const code of ['CH', 'GB', 'UA', 'TR']) {
      expect(inEurope(entry('a:b:chat', { country: code }))).toBe(false)
    }
    expect(EUROPE.size).toBe(31)
  })

  it('own machines keeps every local model, with or without a country', () => {
    expect(all.filter(onOwnMachines)).toEqual([localInGermany, localInUsa, localNowhere])
  })

  it('both filters together keep only the local model in Europe', () => {
    expect(applyFilters(all, ['europe', 'ownMachines'])).toEqual([localInGermany])
    expect(applyFilters(all, [])).toEqual(all)
  })
})

describe('the price band', () => {
  it('tells the cost of reading ten pages and writing one', () => {
    // 3 in, 15 out per million: 10 pages read and 1 written, 670 a page.
    expect(exampleCost(priced(3, 15))).toBeCloseTo((3 * 6700 + 15 * 670) / 1_000_000, 10)
    expect(priceBand(priced(3, 15))).toBe('medium')
  })

  it('changes exactly at its two boundaries', () => {
    expect(priceBand(priced(0, 0))).toBe('free')
    expect(priceBand(priced(0, 0.0001))).toBe('low')
    expect(priceBand(priced(0, outPriceFor(PRICE_LOW_BELOW) * 0.999))).toBe('low')
    expect(priceBand(priced(0, outPriceFor(PRICE_LOW_BELOW) * 1.001))).toBe('medium')
    expect(priceBand(priced(0, outPriceFor(PRICE_HIGH_FROM) * 0.999))).toBe('medium')
    expect(priceBand(priced(0, outPriceFor(PRICE_HIGH_FROM) * 1.001))).toBe('high')
  })

  it('has no band without a price for text', () => {
    // No price published.
    expect(priceBand(entry('a:b:chat', { priceKnown: false }))).toBeNull()
    // Nothing said at all.
    expect(priceBand(entry('a:b:chat'))).toBeNull()
    // Priced per image: not a cost per page.
    const perImage = entry('a:img:image', {
      priceKnown: true,
      priceIn: 0,
      priceOut: 0.04,
      priceInUnit: 'perImage',
      priceOutUnit: 'perImage',
    })
    expect(exampleCost(perImage)).toBeNull()
    expect(priceBand(perImage)).toBeNull()
    // A price without its unit is not guessed.
    expect(priceBand(entry('a:b:chat', { priceKnown: true, priceIn: 1, priceOut: 2 }))).toBeNull()
  })

  it('calls a price another unit only when a unit says so', () => {
    const per1M = { priceKnown: true, priceInUnit: 'per1M', priceOutUnit: 'per1M' }
    expect(
      pricedInAnotherUnit(
        entry('a:img:image', { priceKnown: true, priceOut: 0.04, priceOutUnit: 'perImage' }),
      ),
    ).toBe(true)
    expect(
      pricedInAnotherUnit(
        entry('a:tts:speak', { ...per1M, priceIn: 15, priceOut: 0.02, priceOutUnit: 'perSecond' }),
      ),
    ).toBe(true)
    // Priced by the amount of text, in full or with a part missing.
    expect(pricedInAnotherUnit(priced(3, 15))).toBe(false)
    expect(pricedInAnotherUnit(entry('a:b:chat', { ...per1M, priceIn: 3 }))).toBe(false)
    expect(pricedInAnotherUnit(entry('a:b:chat', { priceKnown: true, priceIn: 1 }))).toBe(false)
    // No price is no other unit either.
    expect(
      pricedInAnotherUnit(entry('a:b:chat', { priceKnown: false, priceOutUnit: 'perImage' })),
    ).toBe(false)
    expect(pricedInAnotherUnit(entry('a:b:chat'))).toBe(false)
  })
})

describe('the speed band', () => {
  it('changes exactly at its two boundaries', () => {
    expect(speedBand(speed(SPEED_FAST_FROM))).toBe('fast')
    expect(speedBand(speed(SPEED_FAST_FROM - 0.1))).toBe('medium')
    expect(speedBand(speed(SPEED_SLOW_BELOW))).toBe('medium')
    expect(speedBand(speed(SPEED_SLOW_BELOW - 0.1))).toBe('slow')
  })
})

describe('what a model can do', () => {
  it('thinks when it takes a level or the catalog says so', () => {
    expect(canThink(entry('a:b:chat', { effortLevels: ['low', 'high'] }))).toBe(true)
    expect(canThink(entry('a:b:chat', { features: ['reasoning'] }))).toBe(true)
    expect(canThink(entry('a:b:chat', { features: ['vision'] }))).toBe(false)
    expect(canThink(entry('a:b:chat'))).toBe(false)
  })

  it('reads images when the catalog says so', () => {
    expect(readsImages(entry('a:b:chat', { features: ['vision'] }))).toBe(true)
    expect(readsImages(entry('a:b:chat'))).toBe(false)
  })

  it('says how many pages it holds, rounded so it reads as "about"', () => {
    expect(pagesAtOnce(entry('a:b:chat', { contextWindow: 200_000 }))).toBe(300)
    expect(pagesAtOnce(entry('a:b:chat', { contextWindow: 128_000 }))).toBe(190)
    expect(pagesAtOnce(entry('a:b:chat', { contextWindow: 1_000_000 }))).toBe(1500)
    expect(pagesAtOnce(entry('a:b:chat', { contextWindow: 4_096 }))).toBe(6)
    expect(pagesAtOnce(entry('a:b:chat', { contextWindow: 0 }))).toBeNull()
    expect(pagesAtOnce(entry('a:b:chat'))).toBeNull()
  })
})

describe('the thinking level of a project', () => {
  const withLevels = entry('a:thinker:chat', { effortLevels: ['low', 'medium', 'high'] })

  it('stays when the new Chat model takes it and goes when not', () => {
    expect(keptEffort(withLevels, 'high')).toBe('high')
    expect(keptEffort(withLevels, 'max')).toBe('')
    expect(keptEffort(entry('a:plain:chat'), 'high')).toBe('')
    expect(keptEffort(null, 'high')).toBe('')
    expect(keptEffort(withLevels, null)).toBe('')
    expect(keptEffort(withLevels, '')).toBe('')
  })

  it('lists no level for a model that takes none', () => {
    expect(effortLevelsOf(withLevels)).toEqual(['low', 'medium', 'high'])
    expect(effortLevelsOf(entry('a:plain:chat'))).toEqual([])
    expect(effortLevelsOf(null)).toEqual([])
  })
})

describe('which filters a list is offered', () => {
  it('offers none for a catalog without facts', () => {
    const bare = [entry('a:one:chat'), entry('a:two:chat')]
    expect(bare.some(hasFacts)).toBe(false)
    expect(filtersFor(bare)).toEqual([])
  })

  it('offers only the filters at least one model passes', () => {
    const list = [
      entry('a:de:chat', { country: 'DE', priceKnown: false }),
      entry('a:us:chat', { country: 'US', features: ['vision'] }),
    ]
    expect(filtersFor(list)).toEqual(['europe', 'images'])
  })

  it('offers "fast here" only once a model was measured fast on this computer', () => {
    const list = [entry('a:quick:chat', { country: 'US' }), entry('a:slow:chat', { country: 'US' })]
    expect(filtersFor(list)).toEqual([])
    expect(filtersFor(list, { 'a:slow:chat': speed(4) })).toEqual([])
    const measured = { 'a:quick:chat': speed(45), 'a:slow:chat': speed(4) }
    expect(filtersFor(list, measured)).toEqual(['fastHere'])
    expect(applyFilters(list, ['fastHere'], measured)).toEqual([list[0]])
  })

  it('counts free and low-priced models as low cost', () => {
    expect(matchesFilter(priced(0, 0), 'lowCost')).toBe(true)
    expect(matchesFilter(priced(0.15, 0.6), 'lowCost')).toBe(true)
    expect(matchesFilter(priced(3, 15), 'lowCost')).toBe(false)
    expect(matchesFilter(entry('a:b:chat', { priceKnown: false }), 'lowCost')).toBe(false)
  })

  it('knows a model has facts from any one of them', () => {
    expect(hasFacts(entry('a:b:chat', { description: 'A model.' }))).toBe(true)
    expect(hasFacts(entry('a:b:chat', { priceKnown: false }))).toBe(true)
    expect(hasFacts(entry('a:b:chat', { local: false }))).toBe(true)
    expect(hasFacts(entry('a:b:chat', { quality: 0 }))).toBe(true)
    expect(hasFacts(entry('a:b:chat', { features: [] }))).toBe(false)
    expect(hasFacts(entry('a:b:chat'))).toBe(false)
  })
})
