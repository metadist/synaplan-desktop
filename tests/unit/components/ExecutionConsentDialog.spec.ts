import { afterEach, describe, expect, it } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import ExecutionConsentDialog from '@/components/ExecutionConsentDialog.vue'
import en from '@/i18n/en.json'

let wrapper: VueWrapper | null = null

function factory(): VueWrapper {
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages: { en } })
  wrapper = mount(ExecutionConsentDialog, {
    attachTo: document.body,
    global: { plugins: [i18n] },
  })
  return wrapper
}

describe('ExecutionConsentDialog', () => {
  afterEach(() => {
    wrapper?.unmount()
    wrapper = null
  })

  it('opens with the safe choice in focus, so Enter never allows by accident', () => {
    const dialog = factory()

    expect(document.activeElement).toBe(dialog.get('[data-testid="chat-consent-not-now"]').element)
    expect(dialog.get('[data-testid="chat-consent"]').attributes('aria-modal')).toBe('true')
  })

  it('passes on the answer of each button', async () => {
    const dialog = factory()

    await dialog.get('[data-testid="chat-consent-not-now"]').trigger('click')
    await dialog.get('[data-testid="chat-consent-allow"]').trigger('click')

    expect(dialog.emitted('answer')).toEqual([[false], [true]])
    expect(dialog.emitted('dismiss')).toBeUndefined()
  })

  it('answers nothing on Escape or a click beside the card', async () => {
    const dialog = factory()

    await dialog.get('[data-testid="chat-consent"]').trigger('keydown', { key: 'Escape' })
    await dialog.get('[data-testid="chat-consent"]').trigger('click')
    await dialog.get('.consent-card').trigger('click')

    expect(dialog.emitted('dismiss')).toHaveLength(2)
    expect(dialog.emitted('answer')).toBeUndefined()
  })
})
