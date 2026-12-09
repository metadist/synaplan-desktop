import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatStarters from '@/components/ChatStarters.vue'

function factory(purpose: string | null, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(ChatStarters, { props: { purpose }, global: { plugins: [i18n] } })
}

const id = (name: string) => `[data-testid="${name}"]`

describe('ChatStarters', () => {
  it('offers four ideas for what the project is for, and hands the whole text over', async () => {
    const wrapper = factory('legal')
    const ideas = wrapper.findAll('.starter')
    expect(ideas).toHaveLength(4)
    expect(ideas[1].text()).toContain(messages.en.chat.starters.legal['2'].title)

    await wrapper.get(id('starter-2')).trigger('click')
    expect(wrapper.emitted('starter')).toEqual([[messages.en.chat.starters.legal['2'].text]])
    // An idea changes nothing about the project.
    expect(wrapper.emitted('purpose')).toBeUndefined()
  })

  it('words the ideas in the language of the window', () => {
    const wrapper = factory('study', 'de')
    expect(wrapper.text()).toContain(messages.de.chat.starters.title)
    expect(wrapper.text()).toContain(messages.de.projects.purposes.study)
    expect(wrapper.get(id('starter-1')).text()).toContain(
      messages.de.chat.starters.study['1'].title,
    )
  })

  it('asks what the project is for when it does not say', async () => {
    const wrapper = factory(null)
    expect(wrapper.findAll('.starter')).toHaveLength(0)
    expect(wrapper.text()).toContain(messages.en.projects.purposeLabel)
    // Nothing to take back yet.
    expect(wrapper.find(id('starters-pick-none')).exists()).toBe(false)

    await wrapper.get(id('starters-pick-data')).trigger('click')
    expect(wrapper.emitted('purpose')).toEqual([['data']])
  })

  it('takes a word it does not know for no answer', () => {
    const wrapper = factory('cooking')
    expect(wrapper.findAll('.starter')).toHaveLength(0)
    expect(wrapper.find(id('starters-pick-study')).exists()).toBe(true)
  })

  it('lets the person change the answer, or take it back', async () => {
    const wrapper = factory('study')
    await wrapper.get(id('starters-change')).trigger('click')
    expect(wrapper.findAll('.starter')).toHaveLength(0)
    expect(wrapper.get(id('starters-pick-study')).attributes('aria-pressed')).toBe('true')
    expect(wrapper.get(id('starters-pick-legal')).attributes('aria-pressed')).toBe('false')

    await wrapper.get(id('starters-pick-none')).trigger('click')
    expect(wrapper.emitted('purpose')).toEqual([['']])
  })

  it('goes back to the ideas when the same answer is picked again, and asks for no save', async () => {
    const wrapper = factory('study')
    await wrapper.get(id('starters-change')).trigger('click')
    await wrapper.get(id('starters-pick-study')).trigger('click')
    expect(wrapper.emitted('purpose')).toBeUndefined()
    expect(wrapper.findAll('.starter')).toHaveLength(4)
  })

  it('shows the ideas of the new answer once the project holds it', async () => {
    const wrapper = factory('study')
    await wrapper.get(id('starters-change')).trigger('click')
    await wrapper.get(id('starters-pick-data')).trigger('click')
    await wrapper.setProps({ purpose: 'data' })
    expect(wrapper.findAll('.starter')).toHaveLength(4)
    expect(wrapper.get(id('starter-1')).text()).toContain(messages.en.chat.starters.data['1'].title)
  })
})
