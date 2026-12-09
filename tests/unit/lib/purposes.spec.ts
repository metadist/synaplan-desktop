import { describe, expect, it } from 'vitest'
import { messages } from '@/i18n'
import {
  PURPOSES,
  PURPOSE_ICONS,
  STARTERS,
  firstGap,
  purposeOf,
  purposePatch,
  withStarter,
} from '@/lib/purposes'

describe('what a project is for', () => {
  it('knows its three purposes and nothing else', () => {
    expect(PURPOSES.map((purpose) => purposeOf(purpose))).toEqual(['study', 'legal', 'data'])
    expect(purposeOf('')).toBeNull()
    expect(purposeOf(null)).toBeNull()
    expect(purposeOf(undefined)).toBeNull()
    // A word of a later version, or of none.
    expect(purposeOf('cooking')).toBeNull()
    expect(purposeOf('Study')).toBeNull()
    expect(Object.keys(PURPOSE_ICONS).sort()).toEqual([...PURPOSES].sort())
  })

  it('sends a purpose with an update only when it changed', () => {
    expect(purposePatch('study', 'study')).toEqual({})
    expect(purposePatch(null, '')).toEqual({})
    expect(purposePatch(undefined, '')).toEqual({})
    expect(purposePatch(null, 'legal')).toEqual({ purpose: 'legal' })
    expect(purposePatch('study', '')).toEqual({ purpose: '' })
    expect(purposePatch('study', 'data')).toEqual({ purpose: 'data' })
    // A word this window does not know reads as none.
    expect(purposePatch('cooking', '')).toEqual({})
  })
})

describe('a starter in the composer', () => {
  it('finds the first gap, the part in brackets', () => {
    const text = 'Explain [topic] in [number] steps.'
    const gap = firstGap(text)
    expect(gap).toEqual({ start: 8, end: 15 })
    expect(text.slice(gap!.start, gap!.end)).toBe('[topic]')
    expect(firstGap('No gap here.')).toBeNull()
    // Empty brackets and a pair across lines are no gap.
    expect(firstGap('An empty [] pair')).toBeNull()
    expect(firstGap('one [\n] two')).toBeNull()
    // The inner pair is the gap when brackets nest.
    const nested = 'See [[note]] here'
    const inner = firstGap(nested)
    expect(nested.slice(inner!.start, inner!.end)).toBe('[note]')
  })

  it('stands alone in an empty composer and above what was typed', () => {
    expect(withStarter('', 'Explain [topic].')).toBe('Explain [topic].')
    expect(withStarter('  \n ', 'Explain [topic].')).toBe('Explain [topic].')
    expect(withStarter(' half a thought ', 'Explain [topic].')).toBe(
      'Explain [topic].\n\nhalf a thought',
    )
  })
})

describe('the ideas to start with, in every language', () => {
  const locales = Object.entries(messages) as Array<[string, (typeof messages)['en']]>

  it.each(locales)('%s: four ideas for each purpose, each with a gap to fill in', (_, locale) => {
    for (const purpose of PURPOSES) {
      const ideas = locale.chat.starters[purpose]
      expect(Object.keys(ideas)).toEqual(STARTERS.map(String))
      for (const idea of Object.values(ideas)) {
        expect(idea.title.trim()).not.toBe('')
        // The line under the ideas tells the person to replace what stands in brackets.
        expect(firstGap(idea.text)).not.toBeNull()
      }
    }
  })

  it.each(locales)('%s: every purpose and "none" has a name', (_, locale) => {
    expect(Object.keys(locale.projects.purposes).sort()).toEqual([...PURPOSES, 'none'].sort())
  })

  it.each(locales)('%s: the line under the ideas shows a gap itself', (_, locale) => {
    expect(firstGap(locale.chat.starters.foot)).not.toBeNull()
  })
})
