import { afterEach, describe, expect, it } from 'vitest'
import { KeepAlive, defineComponent, h, ref } from 'vue'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import type { CatalogEntry, ModelSlot, SpeedFigures } from '@/services/tauri'
import ModelPicker from '@/components/ModelPicker.vue'
import { dismissModals } from '@/composables/useModalFocus'

function entry(id: string, facts: Partial<CatalogEntry> = {}): CatalogEntry {
  const [service, providerId] = id.split(':')
  return {
    id,
    providerId,
    service,
    name: providerId,
    available: true,
    unavailableReason: null,
    ...facts,
  }
}

const perMillion = { priceKnown: true, priceInUnit: 'per1M', priceOutUnit: 'per1M' }

const berlin = entry('acme:berlin:chat', {
  name: 'Berlin',
  country: 'DE',
  ...perMillion,
  priceIn: 3,
  priceOut: 15,
  effortLevels: ['low', 'high'],
})
const paris = entry('acme:paris:chat', {
  name: 'Paris',
  country: 'FR',
  ...perMillion,
  priceIn: 0.1,
  priceOut: 0.4,
})
const dallas = entry('other:dallas:chat', {
  name: 'Dallas',
  country: 'US',
  ...perMillion,
  priceIn: 0.15,
  priceOut: 0.6,
  features: ['vision'],
})
const cellar = entry('own:cellar:chat', { name: 'Cellar', local: true, priceKnown: false })
const offline = entry('acme:offline:chat', {
  name: 'Offline',
  country: 'DE',
  available: false,
  unavailableReason: 'Provider key missing',
})
const withFacts = [berlin, paris, dallas, cellar, offline]

interface Props {
  slotId?: ModelSlot
  entries: CatalogEntry[]
  value?: string
  speed?: Record<string, SpeedFigures>
  busy?: boolean
}

function factory(props: Props, locale = 'en', attachTo?: string) {
  const i18n = createI18n({ legacy: false, locale, fallbackLocale: 'en', messages })
  return mount(ModelPicker, {
    props: { slotId: 'chat', value: '', speed: {}, busy: false, ...props },
    global: { plugins: [i18n], stubs: { teleport: true } },
    attachTo,
  })
}

function press(key: string, shiftKey = false): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, shiftKey, cancelable: true })
  window.dispatchEvent(event)
  return event
}

function optionIds(wrapper: ReturnType<typeof factory>): string[] {
  return wrapper
    .findAll('li.option')
    .map((li) => (li.attributes('data-testid') ?? '').replace('model-option-', ''))
}

function filterIds(wrapper: ReturnType<typeof factory>): string[] {
  return wrapper
    .findAll('button.chip')
    .map((chip) => (chip.attributes('data-testid') ?? '').replace('model-filter-', ''))
}

describe('ModelPicker', () => {
  it('lists every model in the workspace order with its facts', () => {
    const wrapper = factory({ entries: withFacts, value: paris.id })

    expect(wrapper.get('h2').text()).toBe('Models for Chat')
    expect(optionIds(wrapper)).toEqual(withFacts.map((e) => e.id))
    expect(wrapper.get('[data-testid="model-picker-count"]').text()).toContain('5 models')
    // The one in use is marked and has no button of its own.
    const current = wrapper.get(`[data-testid="model-option-${paris.id}"]`)
    expect(current.find('[data-testid="model-in-use"]').exists()).toBe(true)
    expect(wrapper.find(`[data-testid="model-use-${paris.id}"]`).exists()).toBe(false)
    expect(wrapper.find('[data-testid="model-picker-nofacts"]').exists()).toBe(false)
  })

  it('offers only the filters the facts can feed', () => {
    const wrapper = factory({ entries: withFacts })
    // No speed measured: "fast here" is not offered.
    expect(filterIds(wrapper)).toEqual(['europe', 'ownMachines', 'lowCost', 'thinks', 'images'])

    const measured = factory({
      entries: withFacts,
      speed: { [dallas.id]: { firstWordMs: 400, wordsPerSecond: 60, turns: 5 } },
    })
    expect(filterIds(measured)).toContain('fastHere')

    // A use whose speed is never measured gets no speed filter, whatever is in the file.
    const voice = factory({
      slotId: 'voice',
      entries: withFacts,
      speed: { [dallas.id]: { firstWordMs: 400, wordsPerSecond: 60, turns: 5 } },
    })
    expect(filterIds(voice)).not.toContain('fastHere')
    expect(voice.find('[data-testid="fact-speed"]').exists()).toBe(false)
  })

  it('narrows the list by filter, and by several at once', async () => {
    const wrapper = factory({ entries: withFacts })

    await wrapper.get('[data-testid="model-filter-europe"]').trigger('click')
    expect(optionIds(wrapper)).toEqual([berlin.id, paris.id, offline.id])
    expect(wrapper.get('[data-testid="model-filter-europe"]').attributes('aria-pressed')).toBe(
      'true',
    )

    await wrapper.get('[data-testid="model-filter-lowCost"]').trigger('click')
    expect(optionIds(wrapper)).toEqual([paris.id])
    expect(wrapper.get('[data-testid="model-picker-count"]').text()).toContain('1 model')

    await wrapper.get('[data-testid="model-filter-europe"]').trigger('click')
    expect(optionIds(wrapper)).toEqual([paris.id, dallas.id])
  })

  it('finds a model by name and says when nothing is left', async () => {
    const wrapper = factory({ entries: withFacts })

    await wrapper.get('[data-testid="model-picker-search"]').setValue('  dal ')
    expect(optionIds(wrapper)).toEqual([dallas.id])

    await wrapper.get('[data-testid="model-filter-europe"]').trigger('click')
    expect(optionIds(wrapper)).toEqual([])
    expect(wrapper.get('[data-testid="model-picker-none"]').text()).toContain('No model matches.')

    await wrapper.get('[data-testid="model-picker-all"]').trigger('click')
    expect(optionIds(wrapper)).toEqual(withFacts.map((e) => e.id))
  })

  it('picks the model the person chose', async () => {
    const wrapper = factory({ entries: withFacts, value: paris.id })

    await wrapper.get(`[data-testid="model-use-${berlin.id}"]`).trigger('click')

    expect(wrapper.emitted('pick')).toEqual([[berlin.id]])
  })

  it('does not let a model be picked that is not ready, and says why', () => {
    const wrapper = factory({ entries: withFacts })

    const option = wrapper.get(`[data-testid="model-option-${offline.id}"]`)
    expect(option.text()).toContain('Provider key missing')
    expect(
      wrapper.get(`[data-testid="model-use-${offline.id}"]`).attributes('disabled'),
    ).toBeDefined()
  })

  it('holds every pick while a save runs', () => {
    const wrapper = factory({ entries: withFacts, busy: true })
    expect(
      wrapper.get(`[data-testid="model-use-${berlin.id}"]`).attributes('disabled'),
    ).toBeDefined()
  })

  it('hides the filters and says so when the workspace publishes no facts', () => {
    const bare = [entry('acme:one:chat'), entry('acme:two:chat')]
    const wrapper = factory({ entries: bare })

    expect(filterIds(wrapper)).toEqual([])
    expect(wrapper.find('.chips').exists()).toBe(false)
    expect(wrapper.get('[data-testid="model-picker-nofacts"]').text()).toContain(
      'does not publish where its models run',
    )
    // The models can still be picked.
    expect(optionIds(wrapper)).toEqual(bare.map((e) => e.id))
    expect(wrapper.find('[data-testid="model-card"]').exists()).toBe(false)
  })

  it('shows the speed measured here for a model the workspace says nothing else about', () => {
    const bare = [entry('acme:one:chat'), entry('acme:two:chat')]
    const speed = { 'acme:one:chat': { firstWordMs: 300, wordsPerSecond: 60, turns: 4 } }

    const chat = factory({ entries: bare, speed })
    const measured = chat.get('[data-testid="model-option-acme:one:chat"]')
    expect(measured.get('[data-testid="fact-speed"]').text()).toContain('about 60 words a second')
    expect(measured.get('[data-testid="fact-place"]').text()).toContain('Not published')
    // The model beside it has neither a fact nor a measurement: no card.
    expect(
      chat
        .get('[data-testid="model-option-acme:two:chat"]')
        .find('[data-testid="model-card"]')
        .exists(),
    ).toBe(false)

    // Speed is measured for Chat only: another use shows no card for it.
    const docs = factory({ slotId: 'docs', entries: bare, speed })
    expect(docs.find('[data-testid="model-card"]').exists()).toBe(false)
  })

  it('closes when something that cannot wait needs the page', () => {
    const wrapper = factory({ entries: withFacts })
    const other = factory({ entries: withFacts })

    dismissModals()

    expect(wrapper.emitted('close')).toHaveLength(1)
    expect(other.emitted('close')).toHaveLength(1)
    // A picker that is gone is not asked again.
    wrapper.unmount()
    dismissModals()
    expect(other.emitted('close')).toHaveLength(2)
  })

  it('closes on Escape and on its Close button', async () => {
    const wrapper = factory({ entries: withFacts })

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await wrapper.get('[data-testid="model-picker-close"]').trigger('click')

    expect(wrapper.emitted('close')).toHaveLength(2)
  })

  describe('as a dialog over the page', () => {
    afterEach(() => {
      document.body.innerHTML = ''
    })

    it('keeps the keyboard inside while it is open and gives the focus back when it closes', () => {
      // The app with the button that opens the picker, and the picker next to it.
      document.body.innerHTML =
        '<div id="app"><button id="opener" type="button">Compare</button></div><div id="host"></div>'
      const app = document.getElementById('app') as HTMLElement
      const opener = document.getElementById('opener') as HTMLButtonElement
      opener.focus()

      const wrapper = factory({ entries: withFacts }, 'en', '#host')

      // The page behind the picker can be neither reached nor read.
      expect(app.hasAttribute('inert')).toBe(true)
      const search = wrapper.get('[data-testid="model-picker-search"]').element
      expect(document.activeElement).toBe(search)

      const first = wrapper.get('[data-testid="model-picker-close"]').element as HTMLElement
      // "Offline" is last in the list and cannot be picked: its button is no stop.
      const last = wrapper.get(`[data-testid="model-use-${cellar.id}"]`).element as HTMLElement
      last.focus()
      expect(press('Tab').defaultPrevented).toBe(true)
      expect(document.activeElement).toBe(first)
      expect(press('Tab', true).defaultPrevented).toBe(true)
      expect(document.activeElement).toBe(last)
      // Between the two ends Tab is left to the browser.
      ;(search as HTMLElement).focus()
      expect(press('Tab').defaultPrevented).toBe(false)
      // Focus that got out is taken back in.
      opener.focus()
      expect(press('Tab').defaultPrevented).toBe(true)
      expect(document.activeElement).toBe(first)

      wrapper.unmount()
      expect(app.hasAttribute('inert')).toBe(false)
      expect(document.activeElement).toBe(opener)
    })

    it('lets go of the page and closes when its screen is put aside', async () => {
      document.body.innerHTML = '<div id="app"></div><div id="host"></div>'
      const app = document.getElementById('app') as HTMLElement
      const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
      const picking = ref(true)
      // A screen that is kept alive, with the picker open in it.
      const Models = defineComponent({
        setup: () => () =>
          picking.value
            ? h(ModelPicker, {
                slotId: 'chat',
                entries: withFacts,
                value: '',
                speed: {},
                busy: false,
                onClose: () => (picking.value = false),
              })
            : h('p', 'Models'),
      })
      const Chat = defineComponent({ setup: () => () => h('p', 'Chat') })
      const screen = ref<'models' | 'chat'>('models')
      const wrapper = mount(
        defineComponent({
          setup: () => () => h(KeepAlive, () => h(screen.value === 'models' ? Models : Chat)),
        }),
        { global: { plugins: [i18n], stubs: { teleport: true } }, attachTo: '#host' },
      )
      expect(app.hasAttribute('inert')).toBe(true)

      // Something else shows another screen while the picker is open.
      screen.value = 'chat'
      await flushPromises()
      expect(app.hasAttribute('inert')).toBe(false)
      expect(picking.value).toBe(false)
      // Its keys are its own no more.
      expect(press('Escape').defaultPrevented).toBe(false)

      // Back on its screen, the picker is closed and the page is free.
      screen.value = 'models'
      await flushPromises()
      expect(wrapper.text()).toContain('Models')
      expect(wrapper.find('[data-testid="model-picker-close"]').exists()).toBe(false)
      expect(app.hasAttribute('inert')).toBe(false)
      wrapper.unmount()
    })
  })

  it('speaks German', () => {
    const wrapper = factory({ entries: withFacts }, 'de')
    expect(wrapper.get('h2').text()).toBe('Modelle für Chat')
    expect(wrapper.get('[data-testid="model-filter-europe"]').text()).toBe('Läuft in Europa')
  })
})
