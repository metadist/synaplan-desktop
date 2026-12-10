import { describe, expect, it } from 'vitest'
import { paragraphBreak } from '@/composables/useStreamTurn'

describe('paragraphBreak', () => {
  it('adds nothing to an answer that has no words yet', () => {
    expect(paragraphBreak('')).toBe('')
    expect(paragraphBreak('  \n ')).toBe('')
  })

  it('ends a line that is still open with a blank line', () => {
    expect(paragraphBreak('I will read the file.')).toBe('\n\n')
    expect(paragraphBreak('I will read the file.  ')).toBe('\n\n')
  })

  it('adds the one line break that is missing after a single one', () => {
    // "…file.\n" plus the next words would still be one paragraph.
    expect(paragraphBreak('I will read the file.\n')).toBe('\n')
    expect(paragraphBreak('I will read the file.\n  ')).toBe('\n')
  })

  it('adds nothing after a blank line', () => {
    expect(paragraphBreak('I will read the file.\n\n')).toBe('')
    expect(paragraphBreak('I will read the file.\n \t\n')).toBe('')
    expect(paragraphBreak('I will read the file.\n\n\n')).toBe('')
  })
})
