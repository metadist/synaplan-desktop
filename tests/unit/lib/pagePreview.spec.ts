import { describe, expect, it } from 'vitest'
import { isOfflineDataUrl, staticPagePreview, stripCss } from '@/lib/pagePreview'

const GIF = 'data:image/gif;base64,R0lGODlhAQABAAAAACw='

describe('staticPagePreview', () => {
  it('drops scripts, handlers, and remote addresses', () => {
    const html = `<!doctype html><html><head>
      <meta http-equiv="refresh" content="0;url=https://evil.test/go">
      <base href="https://evil.test/">
      <link rel="stylesheet" href="https://evil.test/a.css">
      <script>fetch('https://evil.test/script')</script>
    </head><body>
      <img src="https://evil.test/a.png" alt="remote">
      <img src="${GIF}" alt="local">
      <a href="https://evil.test/page">away</a>
      <div onclick="fetch('https://evil.test/click')" style="background:url(https://evil.test/bg.png)">Hello</div>
    </body></html>`
    const out = staticPagePreview(html)
    expect(out).not.toContain('https://evil.test')
    expect(out).not.toContain('<script')
    expect(out).not.toContain('onclick')
    expect(out).not.toContain('<base')
    expect(out).not.toContain('refresh')
    expect(out).toContain(GIF)
    expect(out).toContain('Hello')
    expect(out).toContain("default-src 'none'")
    expect(out).toContain('img-src data:')
  })

  it('keeps an inline image and drops a javascript address', () => {
    const out = staticPagePreview(`<a href="javascript:fetch('https://evil.test')">x</a>`)
    expect(out).not.toContain('javascript:')
    expect(out).not.toContain('https://evil.test')
    expect(out).toContain('>x<')
  })
})

describe('stripCss', () => {
  it('keeps a data image and removes an import', () => {
    const css = stripCss(`@import url(https://evil.test/a.css); .a { background: url("${GIF}") }`)
    expect(css).not.toContain('https://evil.test')
    expect(css).toContain(GIF)
  })
})

describe('isOfflineDataUrl', () => {
  it('allows image data and refuses html data', () => {
    expect(isOfflineDataUrl(GIF)).toBe(true)
    expect(isOfflineDataUrl('data:text/html,<script>1</script>')).toBe(false)
    expect(isOfflineDataUrl('https://example.test/a.png')).toBe(false)
  })
})
