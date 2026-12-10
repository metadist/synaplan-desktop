import { nextTick, onActivated, onDeactivated, onUnmounted, ref, watch, type Ref } from 'vue'

/** Within this many pixels of the end, the view counts as being at the end. */
const NEAR_THE_END = 48

/**
 * A list that follows new text only while the person is at its end. Once
 * they move up to read, it stays where they are until they come back down
 * or ask for the end.
 *
 * Where the view stands does not say who moved it: while an answer is
 * written the text grows between two looks, and the view is short of the
 * end without anybody having scrolled. So following ends only on a move
 * upwards, which growing text never causes, and starts again at the end.
 *
 * The list must turn the browser's own scroll anchoring off
 * (`overflow-anchor: none`). With it on, a browser moves the view up by
 * itself when something above it loses height, and that move would count
 * as the person's.
 *
 * With anchoring off, nothing keeps the end in view when a message changes
 * its height by itself after it was drawn: a preview that loads, a picture
 * that arrives. So the height of every message is watched, and while the
 * person is at the end the view follows that too. `isMessage` says which
 * children of the list are messages: what else stands in it (the welcome of
 * an empty chat) is read from its top, and its growing moves nothing.
 *
 * The list itself can lose height too, when the window gets shorter: the end
 * is then out of view without a scroll and without a message having changed.
 * So the height of a list that holds a message is watched the same way.
 *
 * A screen that is kept while another one is shown takes its list out of the
 * page. Such a list has no sizes, which reads like "at the end", and the
 * browser forgets where its view stood. So a list out of the page is not
 * read and not moved, and when it is back the view is put where it was: at
 * the end while following, else where the person read.
 */
export function useStickToBottom(
  list: Ref<HTMLElement | null>,
  isMessage: (child: Element) => boolean = () => true,
) {
  const following = ref(true)
  /** Where the view stood when it was last looked at or moved. */
  let lastTop = 0
  /** The list was out of the page when it was last met. */
  let away = false

  function messagesOf(el: HTMLElement): Element[] {
    return Array.from(el.children).filter(isMessage)
  }

  /**
   * Whether the list is in the page, with sizes to read. The first time it
   * is met there again, the view is put back where it was. An empty chat is
   * read from its top, whatever was read before it was emptied.
   */
  function inThePage(el: HTMLElement): boolean {
    if (!el.isConnected || (el.clientHeight === 0 && el.scrollHeight === 0)) {
      away = true
      return false
    }
    if (away) {
      away = false
      if (messagesOf(el).length === 0) {
        el.scrollTop = 0
      } else {
        el.scrollTop = following.value ? el.scrollHeight : lastTop
      }
      lastTop = el.scrollTop
    }
    return true
  }

  function atTheEnd(el: HTMLElement): boolean {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= NEAR_THE_END
  }

  /** Read where the person is. Called on a scroll, and before the view is moved. */
  function look(): void {
    const el = list.value
    if (!el || !inThePage(el)) {
      return
    }
    if (atTheEnd(el)) {
      following.value = true
    } else if (el.scrollTop < lastTop - 1) {
      following.value = false
    }
    lastTop = el.scrollTop
  }

  /** Go to the end. Without `force` only while the view is following. */
  async function scrollToBottom(force = false): Promise<void> {
    if (force) {
      following.value = true
    } else {
      // A move of the person may not have been reported yet.
      look()
    }
    if (!following.value) {
      return
    }
    await nextTick()
    const el = list.value
    // Out of the page there is nothing to move: it goes to the end when it is back.
    if (!el || !inThePage(el)) {
      return
    }
    if (!force) {
      look()
    }
    if (following.value) {
      el.scrollTop = el.scrollHeight
      lastTop = el.scrollTop
    }
  }

  /** A message changed its height by itself: while following, stay at the end. */
  function follow(): void {
    const el = list.value
    if (!el || !inThePage(el)) {
      return
    }
    // A move of the person may not have been reported yet.
    look()
    if (following.value) {
      el.scrollTop = el.scrollHeight
      lastTop = el.scrollTop
    }
  }

  let heights: ResizeObserver | null = null
  let frame: ResizeObserver | null = null
  let messages: MutationObserver | null = null

  /**
   * Watch the height of every message of `el`, also of those that join later,
   * and of `el` itself while it holds a message.
   */
  function watchHeights(el: HTMLElement | null): void {
    heights?.disconnect()
    frame?.disconnect()
    messages?.disconnect()
    heights = null
    frame = null
    messages = null
    if (!el || typeof ResizeObserver === 'undefined' || typeof MutationObserver === 'undefined') {
      return
    }
    const sizes = new ResizeObserver(follow)
    const own = new ResizeObserver(follow)
    const watchAll = (): void => {
      sizes.disconnect()
      own.disconnect()
      const found = messagesOf(el)
      for (const message of found) {
        sizes.observe(message)
      }
      // An empty chat is read from its top: nothing there is followed.
      if (found.length > 0) {
        own.observe(el)
      }
    }
    heights = sizes
    frame = own
    messages = new MutationObserver(watchAll)
    messages.observe(el, { childList: true })
    watchAll()
  }

  watch(
    list,
    (el, old) => {
      old?.removeEventListener('scroll', look)
      el?.addEventListener('scroll', look, { passive: true })
      lastTop = el?.scrollTop ?? 0
      watchHeights(el)
    },
    // As soon as the list is there: a scroll right after it is drawn counts.
    { immediate: true, flush: 'sync' },
  )
  // The screen is put aside and brought back: nothing else may tell, a list
  // without a message is not watched at all.
  onDeactivated(() => {
    away = true
  })
  onActivated(() => {
    const el = list.value
    if (el) {
      inThePage(el)
    }
  })
  onUnmounted(() => {
    list.value?.removeEventListener('scroll', look)
    watchHeights(null)
  })

  return { following, scrollToBottom }
}
