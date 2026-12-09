import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ThinkingLevel from '@/components/ThinkingLevel.vue'

interface Props {
  levels: string[]
  value?: string
  standard?: string
  disabled?: boolean
}

function factory(props: Props, locale = 'en') {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(ThinkingLevel, {
    props: { value: '', standard: '', disabled: false, ...props },
    global: { plugins: [i18n] },
  })
}

function options(wrapper: ReturnType<typeof factory>): string[] {
  return wrapper.findAll('option').map((option) => option.text())
}

describe('ThinkingLevel', () => {
  it('is not shown for a model that takes no level', () => {
    const wrapper = factory({ levels: [], value: 'high' })
    expect(wrapper.find('[data-testid="thinking-level"]').exists()).toBe(false)
  })

  it('offers the levels of the model, cheapest first, after "the model decides"', () => {
    const wrapper = factory({ levels: ['low', 'medium', 'high', 'xhigh'], value: 'high' })

    expect(options(wrapper)).toEqual(['Model decides', 'Low', 'Medium', 'High', 'Very high'])
    const select = wrapper.get('[data-testid="thinking-level-select"]')
    expect((select.element as HTMLSelectElement).value).toBe('high')
    expect(wrapper.get('[data-testid="thinking-level"]').classes()).toContain('set')
  })

  it('names the level a turn runs at when the workspace picks one', () => {
    const wrapper = factory({ levels: ['minimal', 'low', 'high'], standard: 'minimal' })
    expect(options(wrapper)[0]).toBe('Standard (Minimal)')
  })

  it('tells the level the person chose, and "" for handing the choice back', async () => {
    const wrapper = factory({ levels: ['low', 'high'], value: 'low' })
    const select = wrapper.get('[data-testid="thinking-level-select"]')

    await select.setValue('high')
    await select.setValue('')

    expect(wrapper.emitted('change')).toEqual([['high'], ['']])
  })

  it('keeps showing the level of the project until that changes', async () => {
    const wrapper = factory({ levels: ['low', 'high'], value: 'low' })
    const select = wrapper.get('[data-testid="thinking-level-select"]')

    // A pick that is not saved (the project still says "low") is not shown as set.
    await select.setValue('high')
    expect((select.element as HTMLSelectElement).value).toBe('low')

    // Once the project holds it, the control shows it.
    await wrapper.setProps({ value: 'high' })
    expect((select.element as HTMLSelectElement).value).toBe('high')
  })

  it('shows no level when the stored one is not among the levels of the model', () => {
    const wrapper = factory({ levels: ['low', 'high'], value: 'max' })
    const select = wrapper.get('[data-testid="thinking-level-select"]')

    expect((select.element as HTMLSelectElement).value).toBe('')
    expect(wrapper.get('[data-testid="thinking-level"]').classes()).not.toContain('set')
  })

  it('cannot be changed while a turn runs', () => {
    const wrapper = factory({ levels: ['low', 'high'], disabled: true })
    expect(
      wrapper.get('[data-testid="thinking-level-select"]').attributes('disabled'),
    ).toBeDefined()
  })

  it('speaks German', () => {
    const wrapper = factory({ levels: ['none', 'max'], standard: 'none' }, 'de')
    expect(wrapper.text()).toContain('Nachdenken')
    expect(options(wrapper)).toEqual(['Standard (Aus)', 'Aus', 'Maximal'])
  })
})
