import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import SourceChips from '@/components/SourceChips.vue'

const { openUrl } = vi.hoisted(() => ({ openUrl: vi.fn() }))

vi.mock('@/services/tauri', () => ({
  openUrl: (...args: unknown[]) => openUrl(...args),
}))

function factory(content: string, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(SourceChips, { props: { content }, global: { plugins: [i18n] } })
}

describe('SourceChips', () => {
  beforeEach(() => {
    openUrl.mockReset()
    openUrl.mockResolvedValue(undefined)
  })

  it('numbers the sites of an answer and opens one in the browser', async () => {
    const wrapper = factory(
      'Oak [1](https://www.wood.example/oak) and beech [2](https://trees.example.org/beech).',
    )

    const row = wrapper.get('[data-testid="message-sources"]')
    expect(row.text()).toContain('Sources')
    const second = wrapper.get('[data-testid="message-source-1"]')
    expect(second.text()).toBe('2trees.example.org')
    expect(second.attributes('aria-label')).toBe('Open trees.example.org in the browser')
    expect(second.attributes('title')).toBe('https://trees.example.org/beech')

    await second.trigger('click')
    expect(openUrl).toHaveBeenCalledWith('https://trees.example.org/beech')
  })

  it('shows nothing under an answer without a web address', () => {
    expect(factory('I wrote summary.md.').find('[data-testid="message-sources"]').exists()).toBe(
      false,
    )
  })

  it('shows eight and says how many more there are', () => {
    const links = Array.from({ length: 11 }, (_, n) => `[${n}](https://site${n}.example/)`)
    const wrapper = factory(links.join(' '))
    expect(wrapper.findAll('button')).toHaveLength(8)
    expect(wrapper.get('[data-testid="message-sources"]').text()).toContain('and 3 more')
  })

  it('says when the browser could not be opened', async () => {
    const failure = { code: 'open_failed', message: 'no browser' }
    openUrl.mockRejectedValue(failure)
    const wrapper = factory('[1](https://wood.example/oak)')
    await wrapper.get('[data-testid="message-source-0"]').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('failed')).toEqual([[failure]])
  })

  it('is worded in German', () => {
    const wrapper = factory('[1](https://wood.example/oak)', 'de')
    expect(wrapper.get('[data-testid="message-sources"]').text()).toContain('Quellen')
    expect(wrapper.get('[data-testid="message-source-0"]').attributes('aria-label')).toBe(
      'wood.example im Browser öffnen',
    )
  })
})
