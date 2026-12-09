/**
 * Whether this turn needs the file tools (list, read, write) without a skill.
 *
 * A named file routes the turn either way: one that exists is an input, one
 * that does not is a requested output. A mention of the project folder or the
 * out-box does too. Attachments and drops are not signals — they are uploaded
 * to the knowledge folder and never appear in this text.
 */

const FILE_EXTENSIONS = [
  'md',
  'txt',
  'json',
  'csv',
  'html',
  'htm',
  'doc',
  'docx',
  'xls',
  'xlsx',
  'ppt',
  'pptx',
  'pdf',
  'eml',
  'ics',
  'vcf',
] as const

/** Folder words in the five UI languages, plus the product name "out-box". */
const FOLDER_PHRASES = [
  'project folder',
  'out-box',
  'outbox',
  'projektordner',
  'carpeta del proyecto',
  'bandeja de salida',
  'dossier du projet',
  'boîte de sortie',
  'boite de sortie',
  'proje klasör',
  'çıktı kutusu',
]

const EXTENSION_PATTERN = new RegExp(
  `(?:^|[\\s"'“”«»(\\[])([^\\s"'()[\\]<>]+)\\.(${FILE_EXTENSIONS.join('|')})(?=$|[\\s"'.,;:!?)\\]])`,
  'gi',
)

export function namedFiles(text: string): string[] {
  const found: string[] = []
  for (const match of text.matchAll(EXTENSION_PATTERN)) {
    const stem = match[1] ?? ''
    if (stem.includes('://') || stem.toLowerCase().startsWith('www.')) {
      continue
    }
    const name = `${stem}.${match[2]}`
    if (!found.some((have) => have.toLowerCase() === name.toLowerCase())) {
      found.push(name)
    }
  }
  return found
}

export function refersToProjectFolder(text: string): boolean {
  const lower = text.toLocaleLowerCase()
  return FOLDER_PHRASES.some((phrase) => lower.includes(phrase.toLocaleLowerCase()))
}

export function turnNeedsFileTools(text: string): boolean {
  return namedFiles(text).length > 0 || refersToProjectFolder(text)
}

/** The kind of card a website has in a chat, and of a message that asks for a new one. */
export const SITE_CARD = 'site'
/** The kind of a message that speaks of a website as being there: "make the website blue". */
export const SITE_AT_HAND = 'site_change'

interface WithCards {
  artifacts?: ReadonlyArray<{ path: string; kind: string }>
}

/** The website this chat built last: the path of its card. */
export function latestSite(messages: ReadonlyArray<WithCards>): string | null {
  for (let at = messages.length - 1; at >= 0; at -= 1) {
    const cards = messages[at]?.artifacts ?? []
    for (let card = cards.length - 1; card >= 0; card -= 1) {
      if (cards[card]?.kind === SITE_CARD) {
        return cards[card].path
      }
    }
  }
  return null
}

/**
 * Whether a turn is a website turn, and about which site: `null` for none,
 * `{ site: null }` for a new one, `{ site: path }` for the one this chat built.
 *
 * The app says when a message asks for a site, and which (`kind`): a new one,
 * or the one it speaks of as being there. The second is the site this chat
 * built, and a new one only in a chat that built none. After that, the chat
 * is about its site: every later message is a turn about it, unless it asks
 * for a file of another kind or names a file that is no page. Skills make no
 * difference: a project with skills runs every turn with them, and a site is
 * written, not run. Other work has a chat of its own.
 */
export function siteTurnFor(input: {
  kind: string | null
  text: string
  messages: ReadonlyArray<WithCards>
}): { site: string | null } | null {
  if (input.kind === SITE_CARD) {
    return { site: null }
  }
  const earlier = latestSite(input.messages)
  if (input.kind === SITE_AT_HAND) {
    return { site: earlier }
  }
  if (input.kind !== null) {
    return null
  }
  if (!earlier) {
    return null
  }
  const files = namedFiles(input.text)
  const namesOtherFiles = files.some((name) => !/\.html?$/i.test(name))
  if (namesOtherFiles || refersToProjectFolder(input.text)) {
    return null
  }
  return { site: earlier }
}
