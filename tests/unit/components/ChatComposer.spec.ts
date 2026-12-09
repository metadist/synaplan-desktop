import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatComposer from '@/components/ChatComposer.vue'

function composer(props: { editing?: boolean; modelValue?: string } = {}) {
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  return mount(ChatComposer, {
    props: {
      modelValue: 'What is beech?',
      picking: false,
      webSearchOn: false,
      webSearchBusy: false,
      projectId: 'p1',
      sending: false,
      hasChatModel: true,
      agentMode: false,
      hasVoiceModel: false,
      dictationLanguage: 'auto',
      armed: false,
      studioOpen: false,
      ...props,
    },
    global: { plugins: [i18n], stubs: { ThinkingLevel: true } },
  })
}

describe('ChatComposer while the last message is changed', () => {
  const bar = '[data-testid="composer-editing"]'

  it('says nothing of a change while a new message is written', async () => {
    const wrapper = composer()
    expect(wrapper.find(bar).exists()).toBe(false)
    // Escape is left to whatever else listens for it.
    await wrapper.get('textarea').trigger('keydown', { key: 'Escape' })
    expect(wrapper.emitted('cancelEdit')).toBeUndefined()
  })

  it('says what a send does, and lets the message be on Cancel', async () => {
    const wrapper = composer({ editing: true })
    // The sentence is announced; the button beside it is not part of the announcement.
    const said = wrapper.get(`${bar} [role="status"]`)
    expect(said.text()).toContain(
      'You are changing your last message. Sending replaces it and its answer.',
    )
    expect(said.find('button').exists()).toBe(false)

    await wrapper.get('[data-testid="composer-edit-cancel"]').trigger('click')
    expect(wrapper.emitted('cancelEdit')).toHaveLength(1)
  })

  it('lets the message be on Escape, but not on the Escape that closes a candidate', async () => {
    const wrapper = composer({ editing: true })
    const field = wrapper.get('textarea')
    await field.trigger('keydown', { key: 'Escape', isComposing: true })
    expect(wrapper.emitted('cancelEdit')).toBeUndefined()

    await field.trigger('keydown', { key: 'Escape' })
    expect(wrapper.emitted('cancelEdit')).toHaveLength(1)
    expect(wrapper.emitted('send')).toBeUndefined()
  })

  it('still sends on Enter', async () => {
    const wrapper = composer({ editing: true })
    await wrapper.get('textarea').trigger('keydown', { key: 'Enter' })
    expect(wrapper.emitted('send')).toHaveLength(1)
    expect(wrapper.emitted('cancelEdit')).toBeUndefined()
  })
})
