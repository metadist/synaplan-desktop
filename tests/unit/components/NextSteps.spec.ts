import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import NextSteps from '@/components/NextSteps.vue'

function factory(props: { complete: boolean; webOn?: boolean; cut?: boolean }, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(NextSteps, { props, global: { plugins: [i18n] } })
}

const labels = (wrapper: ReturnType<typeof factory>) =>
  wrapper.findAll('button').map((button) => button.text())

describe('NextSteps', () => {
  it('offers to ask again and three ways to take the answer further', async () => {
    const wrapper = factory({ complete: true })
    expect(labels(wrapper)).toEqual(['↻ Ask again', 'Shorter', 'More detail', 'As a table'])

    await wrapper.get('[data-testid="chat-next-again"]').trigger('click')
    await wrapper.get('[data-testid="chat-next-table"]').trigger('click')
    // Asking again carries no text; a request carries the sentence that is sent.
    expect(wrapper.emitted('next')).toEqual([[null], ['Show that as a table.']])
  })

  it('offers to check the sources only where the project searches the web', async () => {
    expect(labels(factory({ complete: true }))).not.toContain('Check the sources')

    const wrapper = factory({ complete: true, webOn: true })
    await wrapper.get('[data-testid="chat-next-sources"]').trigger('click')
    expect(wrapper.emitted('next')).toEqual([
      ['Check that against sources on the web and name them.'],
    ])
  })

  it('offers only to ask again after a turn that did not run to its end', () => {
    const wrapper = factory({ complete: false, webOn: true })
    expect(labels(wrapper)).toEqual(['↻ Ask again'])
    expect(wrapper.find('[data-testid="chat-next-cut"]').exists()).toBe(false)
  })

  it('says that an answer was cut off, and offers to continue it first', async () => {
    const wrapper = factory({ complete: false, cut: true, webOn: true })
    expect(wrapper.get('[data-testid="chat-next-cut"]').text()).toBe('The answer was cut off.')
    expect(labels(wrapper)).toEqual(['Continue →', '↻ Ask again'])

    await wrapper.get('[data-testid="chat-next-continue"]').trigger('click')
    expect(wrapper.emitted('next')).toEqual([
      ['Continue exactly where you stopped. Do not repeat what you already wrote.'],
    ])

    const german = factory({ complete: false, cut: true }, 'de')
    expect(german.get('[data-testid="chat-next-cut"]').text()).toBe(
      messages.de.chat.answerTruncated,
    )
    await german.get('[data-testid="chat-next-continue"]').trigger('click')
    expect(german.emitted('next')).toEqual([[messages.de.chat.next.continueText]])
  })

  it('sends its requests in the language of the window', async () => {
    const wrapper = factory({ complete: true }, 'de')
    expect(labels(wrapper)).toEqual([
      '↻ Noch einmal fragen',
      'Kürzer',
      'Mehr Details',
      'Als Tabelle',
    ])
    await wrapper.get('[data-testid="chat-next-shorter"]').trigger('click')
    expect(wrapper.emitted('next')).toEqual([['Gib mir das noch einmal, kürzer.']])
  })
})
