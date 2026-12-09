import MarkdownIt from 'markdown-it'

/** A web address an answer links to. */
export interface Source {
  url: string
  /** The site as a person names it: the host without `www.`. */
  site: string
}

/**
 * What counts as a link in an answer: a link written as one, or a full
 * address. A bare name with a dot in it is not: `summary.md`, `main.py` and
 * `lib.rs` end in letters that are also country domains, and a file name
 * drawn as a link leads to a site that has nothing to do with the file.
 */
export function withAnswerLinks(md: MarkdownIt): MarkdownIt {
  md.linkify.set({ fuzzyLink: false, fuzzyEmail: false })
  return md
}

const reader = withAnswerLinks(new MarkdownIt({ linkify: true, breaks: true }))

/** Only a web address is opened from an answer. */
export function isWebLink(href: string): boolean {
  return /^https?:\/\//i.test(href.trim())
}

export function siteName(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./i, '')
  } catch {
    return ''
  }
}

/** The address without its fragment: two links into one page are one source. */
function pageOf(url: string): string {
  const at = url.indexOf('#')
  return at === -1 ? url : url.slice(0, at)
}

/**
 * The web addresses an answer links to, each page once, in the order they
 * appear. An address without a site name is left out.
 */
export function sourcesOf(content: string): Source[] {
  if (!content.includes('://')) {
    return []
  }
  const seen = new Set<string>()
  const out: Source[] = []
  for (const block of reader.parse(content, {})) {
    for (const token of block.children ?? []) {
      if (token.type !== 'link_open') {
        continue
      }
      const href = token.attrGet('href') ?? ''
      const site = isWebLink(href) ? siteName(href) : ''
      const page = pageOf(href)
      if (!site || seen.has(page)) {
        continue
      }
      seen.add(page)
      out.push({ url: href, site })
    }
  }
  return out
}
