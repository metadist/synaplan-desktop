import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'

/** What the take says when it is stopped: its text, or `null` when it was given up meanwhile. */
const take = vi.hoisted(() => ({ stop: vi.fn<() => Promise<string | null>>() }))

// A take that is recording, so a click on the microphone stops it.
vi.mock('@/composables/useDictation', async () => {
  const { ref } = await import('vue')
  return {
    useDictation: () => ({
      state: ref('recording'),
      interim: ref(''),
      error: ref(null),
      start: vi.fn(async () => true),
      stop: take.stop,
      cancel: vi.fn(async () => undefined),
    }),
  }
})

import DictationButton from '@/components/DictationButton.vue'

async function stopTheTake() {
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  const wrapper = mount(DictationButton, {
    props: { projectId: 'p1', language: 'auto' },
    global: { plugins: [i18n] },
  })
  await wrapper.get('[data-testid="dictation-toggle"]').trigger('click')
  await flushPromises()
  return wrapper
}

describe('DictationButton at the end of a take', () => {
  it('hands over the text of a take that finished', async () => {
    take.stop.mockResolvedValueOnce('And oak?')
    const wrapper = await stopTheTake()
    expect(wrapper.emitted('done')).toEqual([['And oak?']])
  })

  it('hands over a take that heard nothing as an empty text', async () => {
    take.stop.mockResolvedValueOnce('')
    const wrapper = await stopTheTake()
    expect(wrapper.emitted('done')).toEqual([['']])
  })

  it('hands over nothing for a take that was given up while it was finishing', async () => {
    take.stop.mockResolvedValueOnce(null)
    const wrapper = await stopTheTake()
    expect(wrapper.emitted('done')).toBeUndefined()
  })
})
