import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'

const events = vi.hoisted(() => ({
  done: undefined as ((done: unknown) => void) | undefined,
  failed: undefined as ((failed: unknown) => void) | undefined,
  stopDone: vi.fn(),
  stopFailed: vi.fn(),
}))

vi.mock('@/services/tauri', () => ({
  defaultDeviceName: vi.fn().mockResolvedValue('Test Box'),
  pair: vi.fn(),
  pairWithKey: vi.fn(),
  startBrowserConnect: vi.fn(),
  cancelBrowserConnect: vi.fn(),
  openUrl: vi.fn().mockResolvedValue(undefined),
  validateBaseUrl: vi.fn((url: string) => Promise.resolve(url)),
  onConnectDone: vi.fn((cb: (done: unknown) => void) => {
    events.done = cb
    return Promise.resolve(events.stopDone)
  }),
  onConnectFailed: vi.fn((cb: (failed: unknown) => void) => {
    events.failed = cb
    return Promise.resolve(events.stopFailed)
  }),
  asCommandError: (e: unknown) =>
    e && typeof e === 'object' && 'code' in e ? e : { code: 'unexpected', message: String(e) },
}))

import PairView from '@/views/PairView.vue'
import * as api from '@/services/tauri'
import { useConfigStore } from '@/stores/config'
import { CONNECTED_MOMENT_MS } from '@/composables/useBrowserConnect'

const CONNECT_URL = 'https://web.synaplan.com/connect/desktop?port=50123&state=abc&name=Test+Box'

const paired = {
  paired: true,
  apiBaseUrl: 'https://web.synaplan.com',
  deviceId: 1,
  account: 'owner@example.com',
  keyBackend: 'memory',
  keyIsPlaintext: false,
}

const unpaired = {
  paired: false,
  apiBaseUrl: null,
  deviceId: null,
  keyBackend: 'memory',
  keyIsPlaintext: false,
}

/** The name of the attempt the screen started last. */
function lastNonce(): string {
  return vi.mocked(api.startBrowserConnect).mock.calls.at(-1)![2]
}

/** What the Rust side reports for the attempt the screen waits for. */
function reportDone(nonce = lastNonce()): void {
  events.done?.({ nonce, status: paired })
}

function reportFailed(code: string, nonce = lastNonce()): void {
  events.failed?.({ nonce, error: { code, message: 'server words' } })
}

function factory() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
  return mount(PairView, { global: { plugins: [pinia, i18n] } })
}

/** The button submits its form, like Enter in the server field does. */
function pressConnect(wrapper: ReturnType<typeof factory>) {
  return wrapper.find('[data-testid="pair-welcome"] form').trigger('submit')
}

async function startWaiting(opened = true) {
  vi.mocked(api.startBrowserConnect).mockResolvedValue({ url: CONNECT_URL, opened })
  const wrapper = factory()
  await flushPromises()
  await pressConnect(wrapper)
  await flushPromises()
  return wrapper
}

describe('PairView', () => {
  beforeEach(() => {
    vi.mocked(api.pair).mockReset()
    vi.mocked(api.startBrowserConnect).mockReset()
    vi.mocked(api.cancelBrowserConnect).mockReset().mockResolvedValue(unpaired)
    vi.mocked(api.openUrl).mockClear()
    vi.mocked(api.defaultDeviceName).mockResolvedValue('Test Box')
    events.done = undefined
    events.failed = undefined
    events.stopDone.mockClear()
    events.stopFailed.mockClear()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  describe('connect from the browser', () => {
    it('offers one button and the hosted service on first start', async () => {
      const wrapper = factory()
      await flushPromises()

      expect(wrapper.find('h1').text()).toBe(messages.en.pair.welcomeTitle)
      expect(wrapper.find('[data-testid="pair-connect"]').text()).toBe(messages.en.pair.connect)
      expect(wrapper.find('[data-testid="pair-server"]').text()).toBe('web.synaplan.com')
      expect(wrapper.find('#code').exists()).toBe(false)
    })

    it('opens the connect page for this computer and then waits', async () => {
      const wrapper = await startWaiting()

      expect(api.startBrowserConnect).toHaveBeenCalledTimes(1)
      const [baseUrl, deviceName, nonce, pages] = vi.mocked(api.startBrowserConnect).mock.calls[0]
      expect(baseUrl).toBe('https://web.synaplan.com')
      expect(deviceName).toBe('Test Box')
      expect(nonce).toMatch(/^[0-9a-f]{64}$/)
      expect(pages).toEqual({
        title: messages.en.app.name,
        connected: messages.en.pair.pageConnected,
        failed: messages.en.pair.pageFailed,
      })
      expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(true)
      expect(wrapper.find('h1').text()).toBe(messages.en.pair.waitingTitle)
      expect(wrapper.find('[data-testid="pair-not-opened"]').exists()).toBe(false)
    })

    it('uses a new value for every attempt', async () => {
      const wrapper = await startWaiting()
      await wrapper.find('[data-testid="pair-cancel"]').trigger('click')
      await flushPromises()
      await pressConnect(wrapper)
      await flushPromises()

      const calls = vi.mocked(api.startBrowserConnect).mock.calls
      expect(calls).toHaveLength(2)
      expect(calls[0][2]).not.toBe(calls[1][2])
    })

    it('shows who is signed in, then opens the workspace', async () => {
      vi.useFakeTimers()
      const wrapper = await startWaiting()

      reportDone()
      await flushPromises()

      expect(wrapper.find('[data-testid="pair-done"]').text()).toContain('owner@example.com')
      expect(useConfigStore().paired).toBe(false)

      vi.advanceTimersByTime(CONNECTED_MOMENT_MS)
      expect(useConfigStore().paired).toBe(true)
    })

    it('does not lose the connection when the screen closes during that moment', async () => {
      vi.useFakeTimers()
      const wrapper = await startWaiting()

      reportDone()
      await flushPromises()
      wrapper.unmount()

      expect(useConfigStore().paired).toBe(true)
      expect(api.cancelBrowserConnect).not.toHaveBeenCalled()
    })

    it('says why the server refused and keeps waiting', async () => {
      const wrapper = await startWaiting()

      reportFailed('email_unverified')
      await flushPromises()

      expect(wrapper.find('[data-testid="pair-refusal"]').text()).toBe(
        messages.en.errors.email_unverified,
      )
      expect(wrapper.find('[data-testid="pair-plans"]').exists()).toBe(false)
      expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(true)
    })

    it('leads an account without a plan to the plans page of its server', async () => {
      const wrapper = await startWaiting()

      reportFailed('plan_required')
      await flushPromises()
      expect(wrapper.find('[data-testid="pair-refusal"]').text()).toContain(
        messages.en.errors.plan_required,
      )
      await wrapper.find('[data-testid="pair-plans"]').trigger('click')
      await flushPromises()

      expect(api.openUrl).toHaveBeenCalledWith('https://web.synaplan.com/subscription')
    })

    it('takes the plans from the server the attempt was sent to', async () => {
      vi.mocked(api.startBrowserConnect).mockResolvedValue({
        url: 'https://synaplan.example:8443/connect/desktop?port=50123&state=abc&name=Test+Box',
        opened: true,
      })
      const wrapper = factory()
      await flushPromises()
      await pressConnect(wrapper)
      await flushPromises()

      reportFailed('plan_required')
      await flushPromises()
      await wrapper.find('[data-testid="pair-plans"]').trigger('click')
      await flushPromises()

      expect(api.openUrl).toHaveBeenCalledWith('https://synaplan.example:8443/subscription')
    })

    it('opens the same page again on request', async () => {
      const wrapper = await startWaiting()
      await wrapper.find('[data-testid="pair-open-again"]').trigger('click')
      await flushPromises()

      expect(api.openUrl).toHaveBeenCalledWith(CONNECT_URL)
      expect(api.startBrowserConnect).toHaveBeenCalledTimes(1)
    })

    it('shows the link when this computer could not open a browser', async () => {
      const wrapper = await startWaiting(false)

      expect(wrapper.find('[data-testid="pair-not-opened"]').text()).toBe(
        messages.en.pair.notOpened,
      )
      expect((wrapper.find('[data-testid="pair-link"]').element as HTMLInputElement).value).toBe(
        CONNECT_URL,
      )
      expect(wrapper.find('details').attributes('open')).toBeDefined()
    })

    it('stops waiting on cancel', async () => {
      const wrapper = await startWaiting()
      await wrapper.find('[data-testid="pair-cancel"]').trigger('click')
      await flushPromises()

      const nonce = vi.mocked(api.startBrowserConnect).mock.calls[0][2]
      expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
      expect(api.cancelBrowserConnect).toHaveBeenCalledWith(nonce)
      expect(wrapper.find('[data-testid="pair-welcome"]').exists()).toBe(true)
    })

    describe('a result of an attempt the screen gave up on', () => {
      async function secondAttempt() {
        const wrapper = await startWaiting()
        const first = lastNonce()
        await wrapper.find('[data-testid="pair-cancel"]').trigger('click')
        await flushPromises()
        await pressConnect(wrapper)
        await flushPromises()
        expect(lastNonce()).not.toBe(first)
        return { wrapper, first }
      }

      it('does not pass for the result of the attempt that waits now', async () => {
        const { wrapper, first } = await secondAttempt()

        reportDone(first)
        await flushPromises()

        expect(wrapper.find('[data-testid="pair-done"]').exists()).toBe(false)
        expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(true)
        expect(useConfigStore().paired).toBe(false)
      })

      it('does not show its refusal either', async () => {
        const { wrapper, first } = await secondAttempt()

        reportFailed('plan_required', first)
        await flushPromises()

        expect(wrapper.find('[data-testid="pair-refusal"]').exists()).toBe(false)
      })

      it('is learned from the cancel when the key was kept just before it', async () => {
        vi.useFakeTimers()
        const wrapper = await startWaiting()
        vi.mocked(api.cancelBrowserConnect).mockResolvedValueOnce(paired)

        await wrapper.find('[data-testid="pair-cancel"]').trigger('click')
        await flushPromises()

        expect(wrapper.find('[data-testid="pair-done"]').text()).toContain('owner@example.com')
        vi.advanceTimersByTime(CONNECTED_MOMENT_MS)
        expect(useConfigStore().paired).toBe(true)
      })

      it('is learned from the cancel also when the screen closed', async () => {
        const wrapper = await startWaiting()
        vi.mocked(api.cancelBrowserConnect).mockResolvedValueOnce(paired)

        wrapper.unmount()
        await flushPromises()

        expect(useConfigStore().paired).toBe(true)
      })
    })

    describe('an attempt that is given up on while it is still starting', () => {
      /** A start whose answer the test hands over when it chooses to. */
      function slowStart() {
        let answer!: (value: { url: string; opened: boolean }) => void
        vi.mocked(api.startBrowserConnect).mockReturnValueOnce(
          new Promise((resolve) => {
            answer = resolve
          }),
        )
        return () => answer({ url: CONNECT_URL, opened: true })
      }

      it('is stopped by its own name once it has started, and stays cancelled', async () => {
        const answer = slowStart()
        const wrapper = factory()
        await flushPromises()
        await pressConnect(wrapper)
        await flushPromises()
        const nonce = vi.mocked(api.startBrowserConnect).mock.calls[0][2]

        await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
        await flushPromises()
        vi.mocked(api.cancelBrowserConnect).mockClear()
        answer()
        await flushPromises()

        expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
        expect(api.cancelBrowserConnect).toHaveBeenCalledWith(nonce)
        expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(false)
        expect(wrapper.find('#code').exists()).toBe(true)
      })

      it('is stopped after the screen closed', async () => {
        const answer = slowStart()
        const wrapper = factory()
        await flushPromises()
        await pressConnect(wrapper)
        await flushPromises()
        const nonce = vi.mocked(api.startBrowserConnect).mock.calls[0][2]

        wrapper.unmount()
        vi.mocked(api.cancelBrowserConnect).mockClear()
        answer()
        await flushPromises()

        expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
        expect(api.cancelBrowserConnect).toHaveBeenCalledWith(nonce)
      })

      it('does not stop the attempt that came after it', async () => {
        const answerFirst = slowStart()
        vi.mocked(api.startBrowserConnect).mockResolvedValue({ url: CONNECT_URL, opened: true })
        const wrapper = factory()
        await flushPromises()
        await pressConnect(wrapper)
        await flushPromises()

        // Give up on the first attempt, then start a second one that answers.
        await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
        await flushPromises()
        await wrapper.find('[data-testid="pair-back"]').trigger('click')
        await pressConnect(wrapper)
        await flushPromises()
        const [first, second] = vi.mocked(api.startBrowserConnect).mock.calls.map((c) => c[2])
        expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(true)

        vi.mocked(api.cancelBrowserConnect).mockClear()
        answerFirst()
        await flushPromises()

        expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
        expect(api.cancelBrowserConnect).toHaveBeenCalledWith(first)
        expect(api.cancelBrowserConnect).not.toHaveBeenCalledWith(second)
        expect(wrapper.find('[data-testid="pair-waiting"]').exists()).toBe(true)
      })

      it('shows no error when its start fails afterwards', async () => {
        let fail!: (reason: unknown) => void
        vi.mocked(api.startBrowserConnect).mockReturnValueOnce(
          new Promise((_resolve, reject) => {
            fail = reject
          }),
        )
        const wrapper = factory()
        await flushPromises()
        await pressConnect(wrapper)
        await flushPromises()

        await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
        await flushPromises()
        fail({ code: 'connect_listen', message: 'late' })
        await flushPromises()

        expect(wrapper.find('.banner-error').exists()).toBe(false)
        expect(wrapper.find('#code').exists()).toBe(true)
      })
    })

    it('stops waiting when the screen closes', async () => {
      const wrapper = await startWaiting()
      wrapper.unmount()

      expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
      expect(events.stopDone).toHaveBeenCalledTimes(1)
      expect(events.stopFailed).toHaveBeenCalledTimes(1)
    })

    it('says so when the key cannot be stored, before any browser opens', async () => {
      vi.mocked(api.startBrowserConnect).mockRejectedValue({
        code: 'secret_store_unavailable',
        message: 'no keyring',
      })
      const wrapper = factory()
      await flushPromises()
      await pressConnect(wrapper)
      await flushPromises()

      expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.secret_store_unavailable)
      expect(wrapper.find('[data-testid="pair-welcome"]').exists()).toBe(true)
    })

    it('reports nothing when the attempt was given up on before it could listen', async () => {
      vi.mocked(api.startBrowserConnect).mockRejectedValue({
        code: 'connect_superseded',
        message: 'This connect attempt was given up on before it started.',
      })
      const wrapper = factory()
      await flushPromises()
      await pressConnect(wrapper)
      await flushPromises()

      expect(wrapper.find('.banner-error').exists()).toBe(false)
      expect(wrapper.find('[data-testid="pair-welcome"]').exists()).toBe(true)
    })

    it('connects to another server when the person names one', async () => {
      vi.mocked(api.startBrowserConnect).mockResolvedValue({ url: CONNECT_URL, opened: true })
      const wrapper = factory()
      await flushPromises()

      await wrapper.find('[data-testid="pair-change-server"]').trigger('click')
      await flushPromises()
      await wrapper.find('#server').setValue('https://synaplan.example')
      await pressConnect(wrapper)
      await flushPromises()

      expect(vi.mocked(api.startBrowserConnect).mock.calls[0][0]).toBe('https://synaplan.example')
    })

    it('shows the address field when the address is not usable', async () => {
      vi.mocked(api.startBrowserConnect).mockRejectedValue({ code: 'invalid_url', message: 'no' })
      const wrapper = factory()
      await flushPromises()
      await pressConnect(wrapper)
      await flushPromises()

      expect(wrapper.find('#server').exists()).toBe(true)
      expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.invalid_url)
    })

    it('keeps the last server and says the computer was disconnected', async () => {
      const pinia = createPinia()
      setActivePinia(pinia)
      const config = useConfigStore()
      config.setStatus({
        paired: false,
        apiBaseUrl: null,
        lastApiBaseUrl: 'https://synaplan.example',
        deviceId: null,
        keyBackend: 'memory',
        keyIsPlaintext: false,
      })
      config.markRevoked()
      const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
      const wrapper = mount(PairView, { global: { plugins: [pinia, i18n] } })
      await flushPromises()

      expect(wrapper.find('[data-testid="pair-server"]').text()).toBe('synaplan.example')
      expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.unauthorized)
    })

    it('opens the web address again where the server names another one for itself', async () => {
      vi.mocked(api.startBrowserConnect).mockResolvedValue({ url: CONNECT_URL, opened: true })
      const pinia = createPinia()
      setActivePinia(pinia)
      useConfigStore().setStatus({
        paired: false,
        apiBaseUrl: null,
        lastApiBaseUrl: 'http://localhost:8000',
        lastConnectUrl: 'http://localhost:5173',
        deviceId: null,
        keyBackend: 'memory',
        keyIsPlaintext: false,
      })
      const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
      const wrapper = mount(PairView, { global: { plugins: [pinia, i18n] } })
      await flushPromises()

      expect(wrapper.find('[data-testid="pair-server"]').text()).toBe('localhost:5173')
      await pressConnect(wrapper)
      await flushPromises()
      expect(vi.mocked(api.startBrowserConnect).mock.calls[0][0]).toBe('http://localhost:5173')

      // A pairing code goes to the server's own address.
      await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
      await flushPromises()
      expect((wrapper.find('#address').element as HTMLInputElement).value).toBe(
        'http://localhost:8000',
      )
    })

    it('uses a newly named server for a pairing code too', async () => {
      const pinia = createPinia()
      setActivePinia(pinia)
      useConfigStore().setStatus({
        paired: false,
        apiBaseUrl: null,
        lastApiBaseUrl: 'http://localhost:8000',
        lastConnectUrl: 'http://localhost:5173',
        deviceId: null,
        keyBackend: 'memory',
        keyIsPlaintext: false,
      })
      const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
      const wrapper = mount(PairView, { global: { plugins: [pinia, i18n] } })
      await flushPromises()

      await wrapper.find('[data-testid="pair-change-server"]').trigger('click')
      await flushPromises()
      await wrapper.find('#server').setValue('https://synaplan.example')
      await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
      await flushPromises()

      expect((wrapper.find('#address').element as HTMLInputElement).value).toBe(
        'https://synaplan.example',
      )
    })
  })

  describe('with a pairing code', () => {
    async function manual() {
      const wrapper = factory()
      await flushPromises()
      await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
      await flushPromises()
      return wrapper
    }

    it('shows the invalid-code message when the server rejects the code', async () => {
      vi.mocked(api.pair).mockRejectedValue({ code: 'invalid_code', message: 'nope' })
      const wrapper = await manual()

      await wrapper.find('#address').setValue('https://web.synaplan.com')
      await wrapper.find('#code').setValue('BADCODE')
      await wrapper.find('form').trigger('submit')
      await flushPromises()

      expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.invalid_code)
    })

    it('says so in plain words when another way in took the place of the code', async () => {
      vi.mocked(api.pair).mockRejectedValue({
        code: 'connect_superseded',
        message: 'This connect attempt was given up on before it was done.',
      })
      const wrapper = await manual()

      await wrapper.find('#code').setValue('ABCD1234')
      await wrapper.find('form').trigger('submit')
      await flushPromises()

      expect(wrapper.find('.banner-error').text()).toBe(messages.en.errors.connect_superseded)
      expect(useConfigStore().paired).toBe(false)
    })

    it('stores the paired status on success', async () => {
      vi.mocked(api.pair).mockResolvedValue(paired)
      const wrapper = await manual()

      await wrapper.find('#code').setValue('ABCD1234')
      await wrapper.find('form').trigger('submit')
      await flushPromises()

      expect(api.pair).toHaveBeenCalledWith('https://web.synaplan.com', 'ABCD1234', 'Test Box')
      expect(useConfigStore().paired).toBe(true)
    })

    it('pre-fills the server and the computer name', async () => {
      const wrapper = await manual()

      expect((wrapper.find('#address').element as HTMLInputElement).value).toBe(
        'https://web.synaplan.com',
      )
      expect((wrapper.find('#name').element as HTMLInputElement).value).toBe('Test Box')
    })

    it('stops waiting for the browser when the person switches to a code', async () => {
      const wrapper = await startWaiting()
      await wrapper.find('[data-testid="pair-use-code"]').trigger('click')
      await flushPromises()

      expect(api.cancelBrowserConnect).toHaveBeenCalledTimes(1)
      expect(wrapper.find('#code').exists()).toBe(true)
    })

    it('stays until a code that is on its way has an answer', async () => {
      let answer!: (status: typeof paired) => void
      vi.mocked(api.pair).mockReturnValue(
        new Promise((resolve) => {
          answer = resolve
        }),
      )
      const wrapper = await manual()
      await wrapper.find('#code').setValue('ABCD1234')
      await wrapper.find('form').trigger('submit')
      await flushPromises()

      expect(wrapper.find('[data-testid="pair-back"]').attributes('disabled')).toBeDefined()
      expect(wrapper.find('[data-testid="pair-advanced"]').attributes('disabled')).toBeDefined()

      answer(paired)
      await flushPromises()
      expect(useConfigStore().paired).toBe(true)
    })

    it('goes back to the first screen', async () => {
      const wrapper = await manual()
      await wrapper.find('[data-testid="pair-back"]').trigger('click')

      expect(wrapper.find('[data-testid="pair-welcome"]').exists()).toBe(true)
    })

    it('still offers an existing key for recovery', async () => {
      vi.mocked(api.pairWithKey).mockResolvedValue(paired)
      const wrapper = await manual()
      await wrapper.find('[data-testid="pair-advanced"]').trigger('click')
      await wrapper.find('#key').setValue('a-key')
      await wrapper.find('form').trigger('submit')
      await flushPromises()

      expect(api.pairWithKey).toHaveBeenCalledWith('https://web.synaplan.com', 'a-key')
      expect(useConfigStore().paired).toBe(true)
    })
  })
})
