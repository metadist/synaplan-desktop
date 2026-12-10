import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'

vi.mock('@/services/tauri', () => ({
  readSite: vi.fn(),
  readSitePreview: vi.fn(),
  openSite: vi.fn(),
  revealPath: vi.fn().mockResolvedValue(undefined),
}))

import SiteCard from '@/components/SiteCard.vue'
import * as api from '@/services/tauri'
import type { SiteView } from '@/services/tauri'

const FOLDER = '/home/u/Synaplan/projects/work/out/sites/chairs'
const INDEX = `${FOLDER}/index.html`

function site(over: Partial<SiteView> = {}): SiteView {
  return {
    folder: FOLDER,
    mayOpen: true,
    index: INDEX,
    title: 'Maison Chairs',
    pages: [
      { file: 'index.html', title: 'Maison Chairs' },
      { file: 'collection.html', title: 'The collection' },
      { file: 'contact.html', title: '' },
    ],
    broken: [],
    remote: [],
    script: [],
    modules: [],
    sealed: true,
    ...over,
  }
}

async function factory(locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  const wrapper = mount(SiteCard, {
    props: { path: INDEX, name: 'Chairs', index: 0 },
    global: { plugins: [i18n] },
  })
  await flushPromises()
  return wrapper
}

describe('SiteCard', () => {
  beforeEach(() => {
    vi.mocked(api.readSite).mockReset()
    vi.mocked(api.readSite).mockResolvedValue(site())
    vi.mocked(api.readSitePreview).mockReset()
    vi.mocked(api.readSitePreview).mockResolvedValue(
      '<!doctype html><html><head><title>Maison Chairs</title><style>h1{color:#123}</style>' +
        '<script>window.ran = true</script></head>' +
        '<body><h1>Maison</h1><img src="img/chair.svg"><a href="collection.html">More</a></body></html>',
    )
    vi.mocked(api.openSite).mockReset()
    vi.mocked(api.revealPath).mockClear()
  })

  it('shows the site the app read: its title, its pages and a preview that can load nothing', async () => {
    const wrapper = await factory()

    expect(api.readSite).toHaveBeenCalledWith(INDEX)
    expect(wrapper.get('.site-title').text()).toBe('Maison Chairs')
    expect(wrapper.get('[data-testid="site-count"]').text()).toBe('3 pages')
    const pages = wrapper.get('[data-testid="site-pages"]').text()
    expect(pages).toContain('The collection')
    expect(pages).toContain('collection.html')
    // A page without a title is named by its file.
    expect(pages).toContain('contact.html')
    expect(wrapper.get('[data-testid="site-ready"]').text()).toContain('nothing loads from outside')

    const frame = wrapper.get('iframe')
    expect(frame.attributes('sandbox')).toBe('')
    const shown = frame.attributes('srcdoc') ?? ''
    expect(shown).toContain('Maison')
    expect(shown).not.toContain('<script')
    expect(shown).not.toContain('chair.svg')
    expect(shown).not.toContain('collection.html')
  })

  it('opens the site through the app, which reads it once more', async () => {
    vi.mocked(api.openSite).mockResolvedValue(site())
    const wrapper = await factory()

    const open = wrapper.get('[data-testid="site-open-0"]')
    expect(open.attributes('disabled')).toBeUndefined()
    await open.trigger('click')
    await flushPromises()

    expect(api.openSite).toHaveBeenCalledTimes(1)
    expect(api.openSite).toHaveBeenCalledWith(INDEX)
  })

  it('keeps a site with something from outside closed, and names the file', async () => {
    vi.mocked(api.readSite).mockResolvedValue(
      site({
        mayOpen: false,
        remote: [{ file: 'index.html', found: 'https://fonts.example.com/serif.css' }],
        broken: [{ page: 'collection.html', target: 'team.html' }],
      }),
    )
    const wrapper = await factory()

    const blocked = wrapper.get('[data-testid="site-blocked"]').text()
    expect(blocked).toContain('index.html would load from outside the folder')
    expect(blocked).toContain('https://fonts.example.com/serif.css')
    expect(blocked).toContain(
      'collection.html links to team.html, which is not there or cannot be checked.',
    )
    expect(blocked).toContain('Ask in this chat to fix it')
    expect(wrapper.find('[data-testid="site-ready"]').exists()).toBe(false)

    const open = wrapper.get('[data-testid="site-open-0"]')
    expect(open.attributes('disabled')).toBeDefined()
    await open.trigger('click')
    expect(api.openSite).not.toHaveBeenCalled()
  })

  it('does not decide by itself: a site the app will not open stays closed whatever else it says', async () => {
    // Nothing is listed as in the way, and still the app says no.
    vi.mocked(api.readSite).mockResolvedValue(site({ mayOpen: false, sealed: false }))
    const wrapper = await factory()

    expect(wrapper.get('[data-testid="site-open-0"]').attributes('disabled')).toBeDefined()
    expect(wrapper.get('[data-testid="site-blocked"]').text()).toContain(
      'could not be locked against loading from outside',
    )
  })

  it('says that a site holds script and where, without keeping it shut', async () => {
    vi.mocked(api.readSite).mockResolvedValue(site({ script: ['index.html', 'contact.html'] }))
    const wrapper = await factory()

    const note = wrapper.get('[data-testid="site-script"]').text()
    expect(note).toContain('index.html, contact.html')
    expect(note).toContain('holds script')
    expect(note).toContain('not what script does')
    expect(wrapper.find('[data-testid="site-modules"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="site-open-0"]').attributes('disabled')).toBeUndefined()
    expect(wrapper.find('[data-testid="site-blocked"]').exists()).toBe(false)
  })

  it('says where script is asked for as a module, which may not run, and opens all the same', async () => {
    vi.mocked(api.readSite).mockResolvedValue(
      site({ script: ['index.html', 'shop.html'], modules: ['shop.html'] }),
    )
    const wrapper = await factory()

    const note = wrapper.get('[data-testid="site-modules"]').text()
    expect(note).toContain('as a module in shop.html')
    expect(note).toContain('plain script')
    expect(wrapper.get('[data-testid="site-open-0"]').attributes('disabled')).toBeUndefined()
    expect(wrapper.find('[data-testid="site-blocked"]').exists()).toBe(false)
  })

  it('says nothing about script where there is none', async () => {
    const wrapper = await factory()

    expect(wrapper.find('[data-testid="site-script"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="site-modules"]').exists()).toBe(false)
  })

  it('says so when a site has no first page', async () => {
    vi.mocked(api.readSite).mockResolvedValue(
      site({ mayOpen: false, index: null, pages: [{ file: 'about.html', title: 'About' }] }),
    )
    const wrapper = await factory()

    expect(wrapper.get('[data-testid="site-count"]').text()).toBe('1 page')
    expect(wrapper.get('[data-testid="site-blocked"]').text()).toContain(
      'no first page (index.html)',
    )
  })

  it('shows what the app found after a click, when the files changed since', async () => {
    vi.mocked(api.openSite).mockResolvedValue(
      site({ mayOpen: false, broken: [{ page: 'index.html', target: 'gone.html' }] }),
    )
    const wrapper = await factory()

    await wrapper.get('[data-testid="site-open-0"]').trigger('click')
    await flushPromises()

    expect(wrapper.get('[data-testid="site-blocked"]').text()).toContain('gone.html')
    expect(wrapper.get('[data-testid="site-open-0"]').attributes('disabled')).toBeDefined()
  })

  it('lists five findings of a kind and counts the rest', async () => {
    const remote = Array.from({ length: 8 }, (_, at) => ({
      file: `page-${at}.html`,
      found: `https://cdn.example.com/${at}.js`,
    }))
    vi.mocked(api.readSite).mockResolvedValue(site({ mayOpen: false, remote }))
    const wrapper = await factory()

    const blocked = wrapper.get('[data-testid="site-blocked"]').text()
    expect(blocked).toContain('page-4.html')
    expect(blocked).not.toContain('page-5.html')
    expect(blocked).toContain('and 3 more')
  })

  it('says that a site is gone instead of offering to open it', async () => {
    vi.mocked(api.readSite).mockRejectedValue({ code: 'site_missing', message: 'gone' })
    const wrapper = await factory()

    expect(wrapper.get('[data-testid="site-gone"]').text()).toContain('no longer in the project')
    // The title the turn left is still there, and nothing can be opened.
    expect(wrapper.get('.site-title').text()).toBe('Chairs')
    expect(wrapper.find('[data-testid="site-open-0"]').exists()).toBe(false)
  })

  it('shows the folder of the site and passes on a failure', async () => {
    const wrapper = await factory()
    await wrapper.get('[data-testid="site-reveal-0"]').trigger('click')
    expect(api.revealPath).toHaveBeenCalledWith(INDEX)

    vi.mocked(api.openSite).mockRejectedValue({ code: 'open_failed', message: 'no browser' })
    await wrapper.get('[data-testid="site-open-0"]').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('failed')?.[0]).toEqual([{ code: 'open_failed', message: 'no browser' }])
  })

  it.each(['de', 'es', 'fr', 'tr'])('counts pages in %s', async (locale) => {
    const wrapper = await factory(locale)
    expect(wrapper.get('[data-testid="site-count"]').text()).toMatch(/^3 \S+/)
    expect(wrapper.get('[data-testid="site-count"]').text()).not.toContain('|')
  })
})
