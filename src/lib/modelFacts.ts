import type { CatalogEntry, SpeedFigures } from '@/services/tauri'

/**
 * What the window says about a model, worked out from what the workspace
 * publishes (`CatalogEntry`) and from the speed measured on this computer.
 * Nothing here is a table of providers, countries or prices: a fact the
 * workspace does not send stays unknown.
 */

/**
 * The countries the "Europe" filter keeps (`02_contracts.md` §5): the members
 * of the European Union, the three other states of the European Economic
 * Area, and `EU` for a model the workspace places in the Union as a whole.
 * Switzerland and the United Kingdom are not in it; the card names them.
 */
export const EUROPE: ReadonlySet<string> = new Set([
  ...['AT', 'BE', 'BG', 'CY', 'CZ', 'DE', 'DK', 'EE', 'ES', 'FI', 'FR', 'GR', 'HR', 'HU'],
  ...['IE', 'IT', 'LT', 'LU', 'LV', 'MT', 'NL', 'PL', 'PT', 'RO', 'SE', 'SI', 'SK'],
  ...['IS', 'LI', 'NO'],
  'EU',
])

/** Where a model processes the data. */
export interface ModelPlace {
  /** On the machines of whoever runs the workspace. */
  local: boolean
  /** ISO 3166-1 alpha-2 in upper case, or `EU`. `null`: no country named. */
  country: string | null
}

/** `null` when the workspace publishes neither a country nor "own machines". */
export function placeOf(entry: CatalogEntry): ModelPlace | null {
  const country = entry.country ? entry.country : null
  const local = entry.local === true
  return local || country ? { local, country } : null
}

export function inEurope(entry: CatalogEntry): boolean {
  return !!entry.country && EUROPE.has(entry.country)
}

export function onOwnMachines(entry: CatalogEntry): boolean {
  return entry.local === true
}

/** The name of a country in the language of the window; the code when unknown. */
export function countryName(code: string, locale: string): string {
  try {
    return new Intl.DisplayNames([locale], { type: 'region' }).of(code) ?? code
  } catch {
    return code
  }
}

// ---- Price -----------------------------------------------------------------

/** The only unit the app turns into a cost: one million tokens. */
const PER_MILLION = 'per1M'
/** A page of text, counted the way the price list counts (about 500 words). */
const UNITS_PER_PAGE = 670
/** The example the cost is told for: read ten pages, write one. */
export const EXAMPLE_PAGES_READ = 10
export const EXAMPLE_PAGES_WRITTEN = 1

export type PriceBand = 'free' | 'low' | 'medium' | 'high'
/** Below one US cent for the example the cost is low … */
export const PRICE_LOW_BELOW = 0.01
/** … and from five cents on it is high. */
export const PRICE_HIGH_FROM = 0.05

/**
 * What it costs in US dollars to read ten pages and write one. `null` when no
 * price is published, or when the model is priced in another unit (per image,
 * per second).
 */
export function exampleCost(entry: CatalogEntry): number | null {
  if (
    entry.priceKnown !== true ||
    entry.priceInUnit !== PER_MILLION ||
    entry.priceOutUnit !== PER_MILLION ||
    typeof entry.priceIn !== 'number' ||
    typeof entry.priceOut !== 'number'
  ) {
    return null
  }
  const read = entry.priceIn * EXAMPLE_PAGES_READ * UNITS_PER_PAGE
  const written = entry.priceOut * EXAMPLE_PAGES_WRITTEN * UNITS_PER_PAGE
  return (read + written) / 1_000_000
}

/**
 * A price is published, but not by the amount of text: per image, per
 * second. A price with an amount or a unit missing is not that; it is a price
 * that was not published in full.
 */
export function pricedInAnotherUnit(entry: CatalogEntry): boolean {
  if (entry.priceKnown !== true) {
    return false
  }
  return [entry.priceInUnit, entry.priceOutUnit].some(
    (unit) => typeof unit === 'string' && unit !== '' && unit !== PER_MILLION,
  )
}

export function priceBand(entry: CatalogEntry): PriceBand | null {
  const cost = exampleCost(entry)
  if (cost === null) {
    return null
  }
  if (cost === 0) {
    return 'free'
  }
  if (cost < PRICE_LOW_BELOW) {
    return 'low'
  }
  return cost < PRICE_HIGH_FROM ? 'medium' : 'high'
}

// ---- Speed -----------------------------------------------------------------

export type SpeedBand = 'fast' | 'medium' | 'slow'
/** From thirty words a second on an answer is faster than a person reads. */
export const SPEED_FAST_FROM = 30
/** Below ten words a second a person waits for the text. */
export const SPEED_SLOW_BELOW = 10

export function speedBand(figures: SpeedFigures): SpeedBand {
  if (figures.wordsPerSecond >= SPEED_FAST_FROM) {
    return 'fast'
  }
  return figures.wordsPerSecond < SPEED_SLOW_BELOW ? 'slow' : 'medium'
}

// ---- What a model can do ---------------------------------------------------

/** The model thinks before it answers: it takes a level, or the catalog says so. */
export function canThink(entry: CatalogEntry): boolean {
  return (entry.effortLevels?.length ?? 0) > 0 || (entry.features ?? []).includes('reasoning')
}

export function readsImages(entry: CatalogEntry): boolean {
  return (entry.features ?? []).includes('vision')
}

/**
 * How many pages the model holds at once, question and answer together,
 * rounded to two digits so it reads as "about". `null` when not published.
 */
export function pagesAtOnce(entry: CatalogEntry): number | null {
  if (typeof entry.contextWindow !== 'number' || entry.contextWindow <= 0) {
    return null
  }
  const pages = entry.contextWindow / UNITS_PER_PAGE
  if (pages < 1) {
    return null
  }
  const magnitude = 10 ** Math.max(0, Math.floor(Math.log10(pages)) - 1)
  return Math.round(pages / magnitude) * magnitude
}

/** The thinking levels a model takes, cheapest first. Empty: no level can be set. */
export function effortLevelsOf(entry: CatalogEntry | null | undefined): string[] {
  return entry?.effortLevels ?? []
}

/**
 * The level a project keeps when its Chat model becomes `entry`: the same one
 * when the new model takes it, and none when it does not.
 */
export function keptEffort(
  entry: CatalogEntry | null | undefined,
  level: string | null | undefined,
): string {
  return level && effortLevelsOf(entry).includes(level) ? level : ''
}

// ---- Facts and filters -----------------------------------------------------

/** `true` when the workspace says anything about this model beyond its name. */
export function hasFacts(entry: CatalogEntry): boolean {
  return (
    !!entry.description ||
    typeof entry.quality === 'number' ||
    typeof entry.priceKnown === 'boolean' ||
    !!entry.country ||
    typeof entry.local === 'boolean' ||
    (entry.features?.length ?? 0) > 0 ||
    typeof entry.contextWindow === 'number' ||
    (entry.effortLevels?.length ?? 0) > 0
  )
}

export const MODEL_FILTERS = [
  'europe',
  'ownMachines',
  'lowCost',
  'fastHere',
  'thinks',
  'images',
] as const
export type ModelFilter = (typeof MODEL_FILTERS)[number]

export type SpeedByModel = Record<string, SpeedFigures | undefined>

export function matchesFilter(
  entry: CatalogEntry,
  filter: ModelFilter,
  speed: SpeedByModel = {},
): boolean {
  switch (filter) {
    case 'europe':
      return inEurope(entry)
    case 'ownMachines':
      return onOwnMachines(entry)
    case 'lowCost': {
      const band = priceBand(entry)
      return band === 'free' || band === 'low'
    }
    case 'fastHere': {
      const figures = speed[entry.id]
      return !!figures && speedBand(figures) === 'fast'
    }
    case 'thinks':
      return canThink(entry)
    case 'images':
      return readsImages(entry)
  }
}

/**
 * The filters worth offering for a list: those at least one entry passes. A
 * filter the facts cannot feed is not offered, so a workspace that publishes
 * no facts gets none.
 */
export function filtersFor(entries: CatalogEntry[], speed: SpeedByModel = {}): ModelFilter[] {
  return MODEL_FILTERS.filter((filter) =>
    entries.some((entry) => matchesFilter(entry, filter, speed)),
  )
}

/** The entries that pass every chosen filter, in the order they came. */
export function applyFilters(
  entries: CatalogEntry[],
  filters: readonly ModelFilter[],
  speed: SpeedByModel = {},
): CatalogEntry[] {
  return entries.filter((entry) => filters.every((filter) => matchesFilter(entry, filter, speed)))
}
