import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { PARROT_MAX_QUESTION, PARROT_QUESTIONS } from '@/composables/useParrot'
import { messages } from '@/i18n'
import { EUROPE } from '@/lib/modelFacts'
import { PURPOSES } from '@/lib/purposes'

/**
 * The model consultant is written twice: its rules in the app
 * (`consultant.rs`), its questions and wording in the window. A word one side
 * knows and the other does not is an answer the app refuses or a reason drawn
 * as its code. This holds the two together.
 */
const RULES = readFileSync(
  join(
    dirname(fileURLToPath(import.meta.url)),
    ...['..', '..', '..', 'src-tauri', 'synaplan-core', 'src', 'consultant.rs'],
  ),
  'utf8',
)

const PROJECTS = readFileSync(
  join(
    dirname(fileURLToPath(import.meta.url)),
    ...['..', '..', '..', 'src-tauri', 'synaplan-core', 'src', 'projects', 'mod.rs'],
  ),
  'utf8',
)

const snake = (name: string): string => name.replace(/(?!^)([A-Z])/g, '_$1').toLowerCase()

/** The variants of a Rust enum as they cross the bridge, the default one first. */
function variants(name: string): { all: string[]; first: string | null } {
  const body = new RegExp(`pub enum ${name} \\{([^}]*)\\}`).exec(RULES)?.[1]
  if (body === undefined) {
    throw new Error(`consultant.rs has no enum ${name}`)
  }
  const all: string[] = []
  let first: string | null = null
  let isDefault = false
  for (const line of body.split('\n').map((l) => l.trim())) {
    if (line === '#[default]') {
      isDefault = true
      continue
    }
    const variant = /^([A-Z][A-Za-z]*),?$/.exec(line)?.[1]
    if (variant) {
      all.push(snake(variant))
      if (isDefault) {
        first = snake(variant)
      }
      isDefault = false
    }
  }
  return { all, first }
}

describe('the consultant speaks the same words in the app and in the window', () => {
  it.each([
    ['Work', 'work'],
    ['Place', 'place'],
    ['Priority', 'priority'],
  ] as const)('%s: every answer the window offers is one the app reads', (rust, key) => {
    const { all, first } = variants(rust)

    expect([...PARROT_QUESTIONS[key]].sort()).toEqual([...all].sort())
    // An unanswered question stands for the first choice on both sides.
    expect(PARROT_QUESTIONS[key][0]).toBe(first)
  })

  it('every reason the app gives has its words, in every language', () => {
    const { all } = variants('ReasonCode')
    expect(all.length).toBeGreaterThan(0)

    for (const [language, copy] of Object.entries(messages)) {
      const reasons = (copy as { models: { parrot: { reason: Record<string, string> } } }).models
        .parrot.reason
      expect(Object.keys(reasons).sort(), language).toEqual([...all].sort())
    }
  })

  it('the field takes as long a question as the app sends', () => {
    const limit = /pub const MAX_QUESTION_CHARS: usize = (\d+);/.exec(RULES)?.[1]

    expect(Number(limit)).toBe(PARROT_MAX_QUESTION)
  })

  it('what a project is for is the same list on both sides, and an answer to the first question', () => {
    const list = /pub const PURPOSES: \[&str; (\d+)\] = \[([^\]]*)\]/.exec(PROJECTS)
    if (!list) {
      throw new Error('projects/mod.rs has no PURPOSES list')
    }
    const words = [...list[2].matchAll(/"([a-z]+)"/g)].map((m) => m[1])

    expect(words).toHaveLength(Number(list[1]))
    expect(words).toEqual([...PURPOSES])
    // A purpose answers "work" for the person, so it is one of its choices,
    // and never the one an unanswered question stands for.
    const work: readonly string[] = PARROT_QUESTIONS.work
    for (const purpose of PURPOSES) {
      expect(work.slice(1)).toContain(purpose)
    }
  })

  it('"Europe" is the same list of countries on both sides', () => {
    const list = /pub const EUROPE: \[&str; (\d+)\] = \[([^\]]*)\]/.exec(RULES)
    if (!list) {
      throw new Error('consultant.rs has no EUROPE list')
    }
    const codes = [...list[2].matchAll(/"([A-Z]{2})"/g)].map((m) => m[1])

    expect(codes).toHaveLength(Number(list[1]))
    expect([...codes].sort()).toEqual([...EUROPE].sort())
  })
})
