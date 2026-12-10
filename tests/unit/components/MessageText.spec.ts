import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import MessageText from '@/components/MessageText.vue'

const { openUrl } = vi.hoisted(() => ({ openUrl: vi.fn() }))

vi.mock('@/services/tauri', () => ({
  openUrl: (...args: unknown[]) => openUrl(...args),
}))

function factory(content: string) {
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  return mount(MessageText, {
    props: { content },
    global: { plugins: [i18n] },
  })
}

describe('MessageText', () => {
  it('renders a trusted markdown image so it can display in chat', () => {
    const wrapper = factory('Here is a cat:\n\n![Kaize](https://images.pexels.com/cat.jpg)')
    const img = wrapper.get('img.chat-image')
    expect(img.attributes('src')).toBe('https://images.pexels.com/cat.jpg')
    expect(img.attributes('alt')).toBe('Kaize')
  })

  it('turns an untrusted image source into a caption instead of a broken chip', () => {
    const wrapper = factory('![Kaize](cat.jpg)')
    expect(wrapper.find('img').exists()).toBe(false)
    expect(wrapper.get('.chat-image-fallback').text()).toBe('Kaize')
  })

  it('still renders ordinary markdown', () => {
    const wrapper = factory('**Hello** and a [link](https://synaplan.com)')
    expect(wrapper.html()).toContain('<strong>Hello</strong>')
    expect(wrapper.get('a').attributes('href')).toBe('https://synaplan.com')
  })
})

describe('MessageText links', () => {
  beforeEach(() => {
    openUrl.mockReset()
    openUrl.mockResolvedValue(undefined)
  })

  /** A click as the window gets it; `true` when nothing stopped the window from following the link. */
  function click(element: Element, type = 'click', button = 0): boolean {
    return element.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, button }))
  }

  it('opens a link in the browser and never loads it in the window', async () => {
    const wrapper = factory('Read [the **report**](https://forest.example.org/report).')

    // The click lands on the bold word inside the link.
    const followed = click(wrapper.get('a strong').element)

    expect(followed).toBe(false)
    expect(openUrl).toHaveBeenCalledWith('https://forest.example.org/report')
  })

  it('treats a click with the middle button the same way', () => {
    const wrapper = factory('See https://forest.example.org/report for more.')
    expect(click(wrapper.get('a').element, 'auxclick', 1)).toBe(false)
    expect(openUrl).toHaveBeenCalledWith('https://forest.example.org/report')
  })

  it('opens nothing on the button of the context menu', () => {
    const wrapper = factory('See https://forest.example.org/report for more.')
    // A browser reports that button as an "auxclick" too.
    expect(click(wrapper.get('a').element, 'auxclick', 2)).toBe(false)
    expect(openUrl).not.toHaveBeenCalled()
  })

  it('opens nothing that is not a web address, and still keeps the window where it is', () => {
    const wrapper = factory('[mail](mailto:someone@example.org) and [a page](about.html)')
    for (const link of wrapper.findAll('a')) {
      expect(click(link.element)).toBe(false)
    }
    expect(openUrl).not.toHaveBeenCalled()
  })

  it('leaves a click beside a link alone', () => {
    const wrapper = factory('Plain words and [a link](https://example.org).')
    expect(click(wrapper.get('p').element)).toBe(true)
    expect(openUrl).not.toHaveBeenCalled()
  })

  it('does not draw a file name as a link', () => {
    const wrapper = factory('I wrote summary.md and main.py.')
    expect(wrapper.find('a').exists()).toBe(false)
    expect(wrapper.text()).toContain('summary.md')
  })

  it('says when the browser could not be opened', async () => {
    const failure = { code: 'open_failed', message: 'no browser' }
    openUrl.mockRejectedValue(failure)
    const wrapper = factory('[a link](https://example.org)')
    click(wrapper.get('a').element)
    await flushPromises()
    expect(wrapper.emitted('failed')).toEqual([[failure]])
  })
})
