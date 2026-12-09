import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { mount } from '@vue/test-utils'
import { useStickToBottom } from '@/composables/useStickToBottom'

/**
 * A list 100 high (`view`) whose text is `height` long. jsdom lays nothing
 * out, so the sizes are given, and the top is kept inside them as a browser
 * does.
 */
function mountList(height: number, messages = 0, welcome = false) {
  const size = { height, view: 100 }
  const Host = defineComponent({
    setup(_, { expose }) {
      const list = ref<HTMLElement | null>(null)
      const stick = welcome
        ? useStickToBottom(list, (child) => child.tagName === 'P')
        : useStickToBottom(list)
      expose(stick)
      return () =>
        h('div', { ref: list }, [
          ...(welcome ? [h('section', { key: 'welcome' })] : []),
          ...Array.from({ length: messages }, (_, n) => h('p', { key: n })),
        ])
    },
  })
  const wrapper = mount(Host, { attachTo: document.body })
  const el = wrapper.element as HTMLElement
  let top = 0
  Object.defineProperty(el, 'clientHeight', { get: () => size.view })
  Object.defineProperty(el, 'scrollHeight', { get: () => size.height })
  Object.defineProperty(el, 'scrollTop', {
    get: () => top,
    set: (value: number) => {
      top = Math.max(0, Math.min(value, size.height - size.view))
    },
  })
  const stick = wrapper.vm as unknown as ReturnType<typeof useStickToBottom>
  const scrollTo = async (top: number): Promise<void> => {
    el.scrollTop = top
    await wrapper.trigger('scroll')
  }
  return { wrapper, el, size, stick, scrollTo }
}

describe('useStickToBottom', () => {
  it('follows new text while the person is at the end', async () => {
    const { el, size, stick } = mountList(500)
    await stick.scrollToBottom(true)
    expect(el.scrollTop).toBe(400)

    size.height = 900
    await stick.scrollToBottom()
    expect(el.scrollTop).toBe(800)
    expect(stick.following).toBe(true)
  })

  it('stays where the person reads once they moved up', async () => {
    const { el, size, stick, scrollTo } = mountList(500)
    await stick.scrollToBottom(true)
    await scrollTo(120)
    expect(stick.following).toBe(false)

    size.height = 900
    await stick.scrollToBottom()
    expect(el.scrollTop).toBe(120)
  })

  it('does not take text that grew for a move of the person', async () => {
    const { el, size, stick } = mountList(500)
    await stick.scrollToBottom(true)

    // A long paragraph arrives before the browser reports the last move.
    size.height = 1200
    el.dispatchEvent(new Event('scroll'))
    expect(stick.following).toBe(true)

    await stick.scrollToBottom()
    expect(el.scrollTop).toBe(1100)
  })

  it('sees a move up at once, before the browser has reported it', async () => {
    const { el, size, stick } = mountList(900)
    await stick.scrollToBottom(true)

    // The person moves up and the next word arrives in the same moment.
    el.scrollTop = 300
    size.height = 1000
    await stick.scrollToBottom()

    expect(el.scrollTop).toBe(300)
    expect(stick.following).toBe(false)
  })

  it('goes to the end when asked to, and follows again from there', async () => {
    const { el, size, stick, scrollTo } = mountList(500)
    await stick.scrollToBottom(true)
    await scrollTo(120)

    await stick.scrollToBottom(true)
    expect(el.scrollTop).toBe(400)
    expect(stick.following).toBe(true)

    size.height = 700
    await stick.scrollToBottom()
    expect(el.scrollTop).toBe(600)
  })

  it('follows again once the person is back at the end', async () => {
    const { stick, scrollTo } = mountList(500)
    await stick.scrollToBottom(true)
    await scrollTo(100)
    expect(stick.following).toBe(false)

    // Further down, but not at the end yet.
    await scrollTo(250)
    expect(stick.following).toBe(false)
    // Close to the end counts as the end.
    await scrollTo(360)
    expect(stick.following).toBe(true)
  })

  it('stops listening when the list is gone', async () => {
    const { wrapper, el, stick } = mountList(500)
    await stick.scrollToBottom(true)
    wrapper.unmount()
    el.scrollTop = 0
    el.dispatchEvent(new Event('scroll'))
    expect(stick.following).toBe(true)
  })

  describe('a message that changes its height by itself', () => {
    /** The browser's observer, with the moment it reports left to the test. */
    class Heights {
      static made: Heights[] = []
      watched: Element[] = []
      constructor(private readonly report: () => void) {
        Heights.made.push(this)
      }
      observe(el: Element): void {
        this.watched.push(el)
      }
      unobserve(): void {}
      disconnect(): void {
        this.watched = []
      }
      /** A watched message got another height. */
      changed(): void {
        this.report()
      }
    }
    /** The list's children changed: the browser tells that a moment later. */
    const told = () => new Promise<void>((done) => setTimeout(done, 0))

    beforeEach(() => {
      Heights.made = []
      vi.stubGlobal('ResizeObserver', Heights)
    })
    afterEach(() => {
      vi.unstubAllGlobals()
    })

    it('follows a preview that loads after the turn, while the person is at the end', async () => {
      const { el, size, stick } = mountList(500, 2)
      await stick.scrollToBottom(true)
      expect(Heights.made[0].watched).toHaveLength(2)

      // No new text and no scroll: a card in the last answer got taller.
      size.height = 860
      Heights.made[0].changed()

      expect(el.scrollTop).toBe(760)
      expect(stick.following).toBe(true)
    })

    it('leaves the view where the person reads', async () => {
      const { el, size, stick, scrollTo } = mountList(500, 2)
      await stick.scrollToBottom(true)
      await scrollTo(120)

      size.height = 860
      Heights.made[0].changed()

      expect(el.scrollTop).toBe(120)
      expect(stick.following).toBe(false)
    })

    it('sees a move up that the browser has not reported yet', async () => {
      const { el, size, stick } = mountList(900, 2)
      await stick.scrollToBottom(true)

      el.scrollTop = 300
      size.height = 1260
      Heights.made[0].changed()

      expect(el.scrollTop).toBe(300)
      expect(stick.following).toBe(false)
    })

    it('watches a message that joins the list later', async () => {
      const { el } = mountList(500, 1)
      expect(Heights.made[0].watched).toHaveLength(1)

      const answer = document.createElement('p')
      el.appendChild(answer)
      await told()

      expect(Heights.made[0].watched).toHaveLength(2)
      expect(Heights.made[0].watched).toContain(answer)
    })

    it('watches messages only: what else stands in the list is read from its top', async () => {
      // An empty chat: the welcome, and no message yet.
      const empty = mountList(100, 0, true)
      expect(Heights.made[0].watched).toEqual([])
      // The welcome grows past the view; nothing reports it and nothing moves.
      empty.size.height = 160
      expect(empty.el.scrollTop).toBe(0)

      const answer = document.createElement('p')
      empty.el.appendChild(answer)
      await told()
      expect(Heights.made[0].watched).toEqual([answer])
    })

    it('stays at the end when the window gets shorter', async () => {
      const { el, size, stick } = mountList(500, 2)
      await stick.scrollToBottom(true)
      expect(el.scrollTop).toBe(400)
      // The list itself is watched, by an observer of its own.
      const frame = Heights.made[1]
      expect(frame.watched).toEqual([el])

      // No scroll and no message changed: the list lost height.
      size.view = 40
      frame.changed()

      expect(el.scrollTop).toBe(460)
      expect(stick.following).toBe(true)
    })

    it('leaves a reader further up where they are when the window gets shorter', async () => {
      const { el, size, stick, scrollTo } = mountList(500, 2)
      await stick.scrollToBottom(true)
      await scrollTo(120)

      size.view = 40
      Heights.made[1].changed()

      expect(el.scrollTop).toBe(120)
      expect(stick.following).toBe(false)
    })

    it('watches the list only once it holds a message', async () => {
      const empty = mountList(100, 0, true)
      expect(Heights.made[1].watched).toEqual([])

      empty.el.appendChild(document.createElement('p'))
      await told()
      expect(Heights.made[1].watched).toEqual([empty.el])
    })

    it('stops watching when the list is gone', async () => {
      const { wrapper, el, size, stick } = mountList(500, 2)
      await stick.scrollToBottom(true)
      wrapper.unmount()
      expect(Heights.made[0].watched).toEqual([])
      expect(Heights.made[1].watched).toEqual([])

      size.height = 860
      Heights.made[0].changed()
      expect(el.scrollTop).toBe(400)
    })
  })
})
