import { onMounted, onUnmounted, type Ref } from 'vue'

const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

/** How many open dialogs hold the page behind them. */
let holders = 0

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
 * from is noted before the dialog takes it.
 */
export function useModalFocus(panel: Ref<HTMLElement | null>): {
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

  onMounted(() => {
    opener = document.activeElement
    holders += 1
    page()?.setAttribute('inert', '')
  })

  onUnmounted(() => {
    holders = Math.max(0, holders - 1)
    if (holders === 0) {
      page()?.removeAttribute('inert')
    }
    if (opener instanceof HTMLElement && opener.isConnected) {
      opener.focus()
    }
  })

  return { onTab }
}
