import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatComposer from '@/components/ChatComposer.vue'

const cancelDictation = vi.fn(async () => undefined)

/** Stands in for the microphone: the test says what a take reports, and when. */
const DictationButton = defineComponent({
  name: 'DictationButton',
  emits: ['start', 'interim', 'done', 'error'],
  setup(_, { expose }) {
    expose({ cancel: cancelDictation })
    return () => h('div', { 'data-testid': 'dictation-stub' })
  },
})

function composer(
  props: {
    editing?: boolean
    modelValue?: string
    hasVoiceModel?: boolean
    researchDraft?: {
      depths: string[]
      webAvailable: boolean
      filesReady: number
      thoroughBusy: boolean
      standardLeft: number | null
      thoroughLeft: number | null
      busy: boolean
    } | null
  } = {},
) {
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
    global: { plugins: [i18n], stubs: { ThinkingLevel: true, DictationButton } },
  })
}

describe('ChatComposer and a dictation that was dropped', () => {
  function taking() {
    const wrapper = composer({ hasVoiceModel: true, modelValue: 'What is beech?' })
    const take = wrapper.getComponent(DictationButton)
    const written = (): unknown[] =>
      (wrapper.emitted('update:modelValue') ?? []).map((call) => call[0])
    return { wrapper, take, written }
  }

  it('writes what a running take hears behind the text it began in', async () => {
    const { take, written } = taking()
    take.vm.$emit('start')
    take.vm.$emit('interim', 'and')
    take.vm.$emit('done', 'And oak?')
    expect(written()).toEqual(['What is beech? and', 'What is beech? And oak?'])
  })

  it('still takes the text of a take that reported an error on its way', async () => {
    const { wrapper, take, written } = taking()
    take.vm.$emit('start')
    take.vm.$emit('interim', 'and')
    // The correction failed; the take goes on and transcribes its recording.
    take.vm.$emit('error', { code: 'network', message: 'x' })
    expect(wrapper.emitted('dictationError')).toHaveLength(1)
    take.vm.$emit('interim', 'and oak')
    take.vm.$emit('done', 'And oak?')
    expect(written()).toEqual([
      'What is beech? and',
      'What is beech? and oak',
      'What is beech? And oak?',
    ])
  })

  it('lets a dropped take write nothing more, however late it reports', async () => {
    cancelDictation.mockClear()
    const { wrapper, take, written } = taking()
    take.vm.$emit('start')
    take.vm.$emit('interim', 'and')
    expect(written()).toEqual(['What is beech? and'])

    // Dropped at once, before the microphone has let go.
    const dropped = (wrapper.vm as unknown as { cancelTake: () => Promise<void> }).cancelTake()
    take.vm.$emit('interim', 'and oak')
    await dropped
    expect(cancelDictation).toHaveBeenCalledTimes(1)
    take.vm.$emit('interim', 'and oak too')
    take.vm.$emit('done', 'And oak too?')
    expect(written()).toEqual(['What is beech? and'])

    // The next take is a take like any other.
    await wrapper.setProps({ modelValue: 'half a thought' })
    take.vm.$emit('start')
    take.vm.$emit('done', 'and more')
    expect(written()).toEqual(['What is beech? and', 'half a thought and more'])
  })
})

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

describe('ChatComposer as a research chat', () => {
  const draft = {
    depths: ['quick', 'standard', 'thorough'],
    webAvailable: true,
    filesReady: 0,
    thoroughBusy: false,
    standardLeft: null,
    thoroughLeft: null,
    busy: false,
  }

  it('keeps one box and opens the extra choices under it', async () => {
    const wrapper = composer({ modelValue: 'Which suppliers?', researchDraft: draft })
    expect(wrapper.findAll('textarea')).toHaveLength(1)
    expect(wrapper.get('[data-testid="research-question"]').element.tagName).toBe('TEXTAREA')
    expect(wrapper.find('[data-testid="research-composer"]').exists()).toBe(true)
    expect(wrapper.get('textarea').attributes('placeholder')).toContain('researched')
    const start = wrapper.get('[data-testid="research-start"]')
    expect(start.text()).toContain('Start research')
    await start.trigger('click')
    expect(wrapper.emitted('startResearch')?.[0]?.[0]).toMatchObject({
      depth: 'standard',
      web: true,
      files: false,
    })
    expect(wrapper.emitted('send')).toBeUndefined()

    await wrapper.setProps({ researchDraft: null })
    expect(wrapper.find('[data-testid="research-composer"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="research-question"]').exists()).toBe(false)
    expect(wrapper.get('.composer-row .btn-primary').text()).toContain('Send')
  })

  it('does not start from an empty box', async () => {
    const wrapper = composer({ modelValue: '', researchDraft: draft })
    await wrapper.get('[data-testid="research-start"]').trigger('click')
    expect(wrapper.emitted('startResearch')).toBeUndefined()
  })
})
