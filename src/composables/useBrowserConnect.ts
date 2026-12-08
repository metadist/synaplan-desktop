import { onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import { newConnectState } from '@/lib/connectState'

/** How long the "Connected" moment stays before the workspace opens. */
export const CONNECTED_MOMENT_MS = 1400

export type ConnectPhase = 'idle' | 'starting' | 'waiting' | 'connected'

/**
 * Connect from the browser. `start` opens the connect page and the Rust side
 * waits on this computer for the pairing code that page hands over. The paired
 * status reaches `onConnected` after a short "Connected" moment, so a person
 * coming back from the browser sees what happened before the workspace opens.
 */
export function useBrowserConnect(onConnected: (status: api.Status) => void) {
  const { t } = useI18n()
  const phase = ref<ConnectPhase>('idle')
  /** The address that was opened, for "Open the page again" and for copying. */
  const url = ref('')
  const opened = ref(true)
  /** Why the last exchange was refused. The page in the browser still works. */
  const refusal = ref<api.CommandError | null>(null)
  const account = ref('')

  let listening: Promise<void> | null = null
  let stops: Array<() => void> = []
  let disposed = false
  let moment: ReturnType<typeof setTimeout> | undefined
  let arrived: api.Status | null = null
  /** The attempt this screen is waiting for; empty when it waits for none. */
  let current = ''

  const isCurrent = (nonce: string): boolean => !disposed && current === nonce

  function deliver(): void {
    if (moment !== undefined) {
      clearTimeout(moment)
      moment = undefined
    }
    if (arrived) {
      const status = arrived
      arrived = null
      onConnected(status)
    }
  }

  /** The key is kept: show who is signed in, then hand the status on. */
  function connected(status: api.Status): void {
    current = ''
    refusal.value = null
    account.value = status.account ?? ''
    arrived = status
    phase.value = 'connected'
    moment = setTimeout(deliver, CONNECTED_MOMENT_MS)
  }

  function listen(): Promise<void> {
    // A result counts only for the attempt this screen waits for. What an
    // attempt it gave up on still produced reaches it through `cancel`.
    listening ??= Promise.all([
      api.onConnectDone((done) => {
        if (isCurrent(done.nonce)) {
          connected(done.status)
        }
      }),
      api.onConnectFailed((failed) => {
        if (isCurrent(failed.nonce)) {
          refusal.value = failed.error
        }
      }),
    ]).then((unlisten) => {
      if (disposed) {
        unlisten.forEach((stop) => stop())
      } else {
        stops = unlisten
      }
    })
    return listening
  }

  /**
   * Cancel, a pairing code instead, or leaving the screen can all happen
   * while an attempt is still starting. Each step therefore checks that it
   * still belongs to the attempt the screen waits for, and an attempt that
   * started after it was given up on is stopped again, by its own name.
   */
  async function start(baseUrl: string, deviceName: string): Promise<void> {
    const nonce = newConnectState()
    current = nonce
    refusal.value = null
    phase.value = 'starting'
    try {
      await listen()
      if (!isCurrent(nonce)) {
        return
      }
      const started = await api.startBrowserConnect(baseUrl, deviceName, nonce, {
        title: t('app.name'),
        connected: t('pair.pageConnected'),
        failed: t('pair.pageFailed'),
      })
      if (!isCurrent(nonce)) {
        void api.cancelBrowserConnect(nonce)
        return
      }
      url.value = started.url
      opened.value = started.opened
      phase.value = 'waiting'
    } catch (e) {
      if (!isCurrent(nonce)) {
        return
      }
      current = ''
      phase.value = 'idle'
      // The Rust side saw the attempt given up on before it could listen.
      if (api.asCommandError(e).code === 'connect_superseded') {
        return
      }
      throw e
    }
  }

  async function cancel(): Promise<void> {
    const nonce = current
    current = ''
    phase.value = 'idle'
    url.value = ''
    refusal.value = null
    const status = await api.cancelBrowserConnect(nonce || undefined)
    // The cancel can land just after the exchange kept its key.
    if (status?.paired && !disposed && phase.value === 'idle') {
      connected(status)
    }
  }

  async function openAgain(): Promise<void> {
    if (url.value) {
      await api.openUrl(url.value)
    }
  }

  onUnmounted(() => {
    const nonce = current
    disposed = true
    current = ''
    stops.forEach((stop) => stop())
    stops = []
    if (phase.value === 'waiting' || phase.value === 'starting') {
      void api.cancelBrowserConnect(nonce || undefined).then((status) => {
        // Connected in the very moment the screen closed: say so anyway.
        if (status?.paired) {
          onConnected(status)
        }
      })
    }
    deliver()
  })

  return { phase, url, opened, refusal, account, start, cancel, openAgain }
}
