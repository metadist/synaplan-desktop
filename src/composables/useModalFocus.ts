import { onDeactivated, onMounted, onUnmounted, type Ref } from 'vue'

const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

/** The open dialogs that hold the page behind them, each with the way to close it. */
const holders = new Set<() => void>()

/**
 * Close every dialog that holds the page. For what cannot wait behind one and
 * is drawn inside the page itself, such as the question the app asks when its
 * window is closed: the page must be reachable again before it is shown.
 */
export function dismissModals(): void {
  for (const close of [...holders]) {
    close()
  }
}

/** The app itself. A dialog is drawn next to it, not inside it. */
function page(): HTMLElement | null {
  return document.getElementById('app')
}

/**
 * Keeps the keyboard inside a dialog that covers the page. While the dialog
 * is open the page behind it can be neither reached nor read, Tab goes round
 * inside the dialog, and when it closes the focus is back where it was.
 *
 * Call it before the component's own `onMounted`, so the place the focus came
 * from is noted before the dialog takes it. `close` is how the dialog is
 * closed from outside (see `dismissModals`).
 */
export function useModalFocus(
  panel: Ref<HTMLElement | null>,
  close: () => void,
): {
  onTab: (event: KeyboardEvent) => void
} {
  let opener: Element | null = null

  function stops(): HTMLElement[] {
    return Array.from(panel.value?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])
  }

  function onTab(event: KeyboardEvent): void {
    if (event.key !== 'Tab') {
      return
    }
    const items = stops()
    if (items.length === 0) {
      event.preventDefault()
      return
    }
    const first = items[0]
    const last = items[items.length - 1]
    const active = document.activeElement
    const inside = !!active && !!panel.value?.contains(active)
    if (event.shiftKey && (active === first || !inside)) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && (active === last || !inside)) {
      event.preventDefault()
      first.focus()
    }
  }

  /** Lets go of the page. Done once, however often it is asked. */
  function release(): void {
    if (!holders.delete(close)) {
      return
    }
    if (holders.size === 0) {
      page()?.removeAttribute('inert')
    }
  }

  onMounted(() => {
    opener = document.activeElement
    holders.add(close)
    page()?.setAttribute('inert', '')
  })

  // A screen that is kept alive is put aside when another one is shown, not
  // taken down, and its dialog with it. The dialog would go on holding the
  // page, which is another screen by then. It lets go at once and closes.
  onDeactivated(() => {
    if (holders.has(close)) {
      release()
      close()
    }
  })

  onUnmounted(() => {
    release()
    if (opener instanceof HTMLElement && opener.isConnected) {
      opener.focus()
    }
  })

  return { onTab }
}
