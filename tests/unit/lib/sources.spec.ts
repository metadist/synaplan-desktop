import { describe, expect, it } from 'vitest'
import MarkdownIt from 'markdown-it'
import { isWebLink, siteName, sourcesOf, withAnswerLinks } from '@/lib/sources'

describe('the sources of an answer', () => {
  it('lists each page once, in the order the answer names them', () => {
    const answer = [
      'Oak is hard [1](https://www.wood.example/oak#density) and heavy.',
      'See also https://en.encyclopedia.example/wiki/Oak and',
      'again [the same page](https://www.wood.example/oak#uses).',
      '- [Forestry report](http://forest.example.org/report.pdf)',
    ].join('\n')

    expect(sourcesOf(answer)).toEqual([
      { url: 'https://www.wood.example/oak#density', site: 'wood.example' },
      { url: 'https://en.encyclopedia.example/wiki/Oak', site: 'en.encyclopedia.example' },
      { url: 'http://forest.example.org/report.pdf', site: 'forest.example.org' },
    ])
  })

  it('takes only web addresses', () => {
    const answer = [
      '[mail](mailto:someone@example.org) [file](file:///etc/hosts) [page](about.html)',
      '[script](javascript:alert(1)) [anchor](#top) `https://in.code.example`',
    ].join('\n')
    expect(sourcesOf(answer)).toEqual([])
    expect(sourcesOf('No links here.')).toEqual([])
    expect(sourcesOf('')).toEqual([])
  })

  it('does not take a file name for a site', () => {
    // The endings are country domains too: Moldova, Paraguay, Serbia, St Helena.
    const answer = 'I wrote summary.md, main.py, lib.rs and run.sh, and mailed nobody@example.org.'
    expect(sourcesOf(answer)).toEqual([])

    const md = withAnswerLinks(new MarkdownIt({ linkify: true }))
    expect(md.render(answer)).not.toContain('<a ')
    // A full address is still a link without being written as one.
    expect(md.render('Read https://example.org/a.')).toContain('<a href="https://example.org/a"')
  })

  it('names a site by its host without www', () => {
    expect(siteName('https://www.Example.org/a?b=1')).toBe('example.org')
    expect(siteName('https://docs.example.org:8443/')).toBe('docs.example.org')
    expect(siteName('not an address')).toBe('')
  })

  it('opens web addresses only', () => {
    expect(isWebLink('https://example.org')).toBe(true)
    expect(isWebLink(' HTTP://example.org')).toBe(true)
    for (const other of [
      'mailto:a@example.org',
      'file:///etc/hosts',
      'javascript:alert(1)',
      '#top',
      'about.html',
      '',
    ]) {
      expect(isWebLink(other)).toBe(false)
    }
  })
})
