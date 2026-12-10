/**
 * What a project is for. The app reads the same words (`PURPOSES` in
 * `projects/mod.rs`) and the model consultant uses them for its first
 * question; `tests/unit/gates/parrotContract.spec.ts` holds the lists together.
 */
export const PURPOSES = ['study', 'legal', 'data'] as const
export type Purpose = (typeof PURPOSES)[number]

export const PURPOSE_ICONS: Record<Purpose, string> = {
  study: '🎓',
  legal: '⚖️',
  data: '📊',
}
/** A project that does not say what it is for. */
export const NO_PURPOSE_ICON = '✨'

/** The ideas an empty chat offers for each purpose (`chat.starters.<purpose>.<n>`). */
export const STARTERS = [1, 2, 3, 4] as const

/** The purpose a project holds, or `null` for none and for a word this window does not know. */
export function purposeOf(raw: string | null | undefined): Purpose | null {
  return PURPOSES.find((purpose) => purpose === raw) ?? null
}

/**
 * The part of a project update that says what the project is for: nothing
 * when the choice is what the project already holds.
 */
export function purposePatch(
  held: string | null | undefined,
  chosen: string,
): { purpose?: string } {
  return (purposeOf(held) ?? '') === chosen ? {} : { purpose: chosen }
}

/** The first gap of a text: what stands in [brackets] is the person's to fill in. */
export function firstGap(text: string): { start: number; end: number } | null {
  const gap = /\[[^[\]\n]+\]/.exec(text)
  return gap ? { start: gap.index, end: gap.index + gap[0].length } : null
}

/** A starter as it goes into the composer. What the person had typed there stays, under it. */
export function withStarter(typed: string, starter: string): string {
  const kept = typed.trim()
  return kept ? `${starter}\n\n${kept}` : starter
}
