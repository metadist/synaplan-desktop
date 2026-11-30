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

  function listen(): Promise<void> {
    listening ??= Promise.all([
      api.onConnectDone((status) => {
        refusal.value = null
        account.value = status.account ?? ''
        arrived = status
        phase.value = 'connected'
        moment = setTimeout(deliver, CONNECTED_MOMENT_MS)
      }),
      api.onConnectFailed((error) => {
        refusal.value = error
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

  async function start(baseUrl: string, deviceName: string): Promise<void> {
    refusal.value = null
    phase.value = 'starting'
    try {
      await listen()
      const started = await api.startBrowserConnect(baseUrl, deviceName, newConnectState(), {
        title: t('app.name'),
        connected: t('pair.pageConnected'),
        failed: t('pair.pageFailed'),
      })
      url.value = started.url
      opened.value = started.opened
      phase.value = 'waiting'
    } catch (e) {
      phase.value = 'idle'
      throw e
    }
  }

  async function cancel(): Promise<void> {
    phase.value = 'idle'
    url.value = ''
    refusal.value = null
    await api.cancelBrowserConnect()
  }

  async function openAgain(): Promise<void> {
    if (url.value) {
      await api.openUrl(url.value)
    }
  }

  onUnmounted(() => {
    disposed = true
    stops.forEach((stop) => stop())
    stops = []
    if (phase.value === 'waiting' || phase.value === 'starting') {
      void api.cancelBrowserConnect()
    }
    deliver()
  })

  return { phase, url, opened, refusal, account, start, cancel, openAgain }
}
