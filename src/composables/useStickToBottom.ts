import { nextTick, onUnmounted, ref, watch, type Ref } from 'vue'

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
 */
export function useStickToBottom(list: Ref<HTMLElement | null>) {
  const following = ref(true)
  /** Where the view stood when it was last looked at or moved. */
  let lastTop = 0

  function atTheEnd(el: HTMLElement): boolean {
    return el.scrollHeight - el.scrollTop - el.clientHeight <= NEAR_THE_END
  }

  /** Read where the person is. Called on a scroll, and before the view is moved. */
  function look(): void {
    const el = list.value
    if (!el) {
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
    if (!el) {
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

  watch(
    list,
    (el, old) => {
      old?.removeEventListener('scroll', look)
      el?.addEventListener('scroll', look, { passive: true })
      lastTop = el?.scrollTop ?? 0
    },
    // As soon as the list is there: a scroll right after it is drawn counts.
    { immediate: true, flush: 'sync' },
  )
  onUnmounted(() => list.value?.removeEventListener('scroll', look))

  return { following, scrollToBottom }
}
