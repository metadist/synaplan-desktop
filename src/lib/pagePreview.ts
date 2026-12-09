/**
 * A static, offline preview of an agent-written HTML page.
 *
 * The chat shows this before the person chooses Open. The original file is
 * left untouched for that action. Scripts are removed, and every address that
 * is not an inline image or font is removed, so the preview cannot send data
 * off the computer. The iframe also carries an app-set content policy.
 */

const CSP = [
  "default-src 'none'",
  "style-src 'unsafe-inline'",
  'img-src data:',
  'font-src data:',
  'media-src data:',
].join('; ')

const DROP_SELECTOR = [
  'script',
  'noscript',
  'iframe',
  'object',
  'embed',
  'applet',
  'frame',
  'frameset',
  'link',
  'base',
  'meta',
  'portal',
].join(',')

const RESOURCE_ATTRIBUTES = new Set([
  'src',
  'href',
  'poster',
  'action',
  'formaction',
  'background',
  'xlink:href',
])

/** Inline image or font bytes. Anything else can leave the machine. */
export function isOfflineDataUrl(value: string): boolean {
  const url = value
    .trim()
    .toLowerCase()
    .replace(/[\u0000-\u001f\s]+/g, '')
  if (!url.startsWith('data:')) return false
  const header = url.slice('data:'.length).split(',', 1)[0] ?? ''
  const type = header.split(';', 1)[0] ?? ''
  return (
    type.startsWith('image/') ||
    type.startsWith('font/') ||
    type.startsWith('application/font') ||
    type.startsWith('application/x-font') ||
    type.startsWith('application/vnd.ms-fontobject')
  )
}

/** Drop remote `url(...)` and `@import` so a style sheet cannot fetch. */
export function stripCss(css: string): string {
  return css
    .replace(/@import\b[^;]*;?/gi, '')
    .replace(/url\(\s*(['"]?)([\s\S]*?)\1\s*\)/gi, (full, _quote: string, raw: string) =>
      isOfflineDataUrl(raw) ? full : 'none',
    )
}

function isResourceAttribute(name: string): boolean {
  const lower = name.toLowerCase()
  return RESOURCE_ATTRIBUTES.has(lower) || lower.endsWith(':href')
}

function scrubElement(el: Element): void {
  if (el.tagName === 'STYLE') {
    el.textContent = stripCss(el.textContent ?? '')
  }
  for (const attr of [...el.attributes]) {
    const name = attr.name.toLowerCase()
    if (name.startsWith('on') || name === 'srcset' || name === 'imagesrcset') {
      el.removeAttribute(attr.name)
      continue
    }
    if (name === 'style') {
      const next = stripCss(attr.value)
      if (next.trim() === '') el.removeAttribute(attr.name)
      else el.setAttribute(attr.name, next)
      continue
    }
    if (isResourceAttribute(attr.name) && !isOfflineDataUrl(attr.value)) {
      el.removeAttribute(attr.name)
    }
  }
}

function scrubTree(root: ParentNode): void {
  for (const el of [...root.querySelectorAll(DROP_SELECTOR)]) {
    el.remove()
  }
  for (const template of [...root.querySelectorAll('template')]) {
    scrubTree(template.content)
  }
  for (const el of [...root.querySelectorAll('*')]) {
    scrubElement(el)
  }
}

/** HTML for an iframe `srcdoc`. Scripts are gone and remote addresses are gone. */
export function staticPagePreview(html: string): string {
  const doc = new DOMParser().parseFromString(html, 'text/html')
  scrubTree(doc)
  const meta = doc.createElement('meta')
  meta.setAttribute('http-equiv', 'Content-Security-Policy')
  meta.setAttribute('content', CSP)
  doc.head.insertBefore(meta, doc.head.firstChild)
  return `<!DOCTYPE html>${doc.documentElement.outerHTML}`
}
