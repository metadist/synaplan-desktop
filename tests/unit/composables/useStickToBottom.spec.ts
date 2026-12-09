import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, KeepAlive, nextTick, ref, type Ref } from 'vue'
import { mount } from '@vue/test-utils'
import { useStickToBottom } from '@/composables/useStickToBottom'

type Size = { height: number; view: number }
type Stick = ReturnType<typeof useStickToBottom>

/** A component with the list: its messages are `<p>`, the welcome of an empty chat is not. */
function listHost(messages: Ref<number>, welcome: boolean) {
  return defineComponent({
    setup(_, { expose }) {
      const list = ref<HTMLElement | null>(null)
      const stick = welcome
        ? useStickToBottom(list, (child) => child.tagName === 'P')
        : useStickToBottom(list)
      expose(stick)
      return () =>
        h('div', { ref: list }, [
          ...(welcome ? [h('section', { key: 'welcome' })] : []),
          ...Array.from({ length: messages.value }, (_, n) => h('p', { key: n })),
        ])
    },
  })
}

/**
 * jsdom lays nothing out, so the sizes are given, and the top is kept inside
 * them as a browser does. A list that is out of the page has no sizes.
 * `forget` is what a browser does with the view of a list taken out of the page.
 */
function sized(el: HTMLElement, size: Size) {
  let top = 0
  Object.defineProperty(el, 'clientHeight', { get: () => (el.isConnected ? size.view : 0) })
  Object.defineProperty(el, 'scrollHeight', { get: () => (el.isConnected ? size.height : 0) })
  Object.defineProperty(el, 'scrollTop', {
    get: () => top,
    set: (value: number) => {
      top = Math.max(0, Math.min(value, size.height - size.view))
    },
  })
  return {
    forget: (): void => {
      top = 0
    },
  }
}

/** A list 100 high (`view`) whose text is `height` long. */
function mountList(height: number, messages = 0, welcome = false) {
  const size = { height, view: 100 }
  const wrapper = mount(listHost(ref(messages), welcome), { attachTo: document.body })
  const el = wrapper.element as HTMLElement
  sized(el, size)
  const stick = wrapper.vm as unknown as Stick
  const scrollTo = async (top: number): Promise<void> => {
    el.scrollTop = top
    await wrapper.trigger('scroll')
  }
  return { wrapper, el, size, stick, scrollTo }
}

/**
 * The same list on a screen that is kept while another one is shown, the way
 * the app keeps its screens. `putAside` shows the other screen: the list
 * leaves the page and the browser forgets where its view stood.
 */
function mountKept(height: number, messages = 2, welcome = false) {
  const size = { height, view: 100 }
  const shown = ref(true)
  const count = ref(messages)
  const Chat = listHost(count, welcome)
  const Other = defineComponent({ render: () => h('aside') })
  const Screens = defineComponent({
    setup: () => () => h(KeepAlive, null, { default: () => h(shown.value ? Chat : Other) }),
  })
  const wrapper = mount(Screens, { attachTo: document.body })
  const chat = wrapper.findComponent(Chat)
  const el = chat.element as HTMLElement
  const { forget } = sized(el, size)
  const stick = chat.vm as unknown as Stick
  const scrollTo = async (top: number): Promise<void> => {
    el.scrollTop = top
    el.dispatchEvent(new Event('scroll'))
    await nextTick()
  }
  const putAside = async (): Promise<void> => {
    shown.value = false
    await nextTick()
    forget()
  }
  const bringBack = async (): Promise<void> => {
    shown.value = true
    await nextTick()
  }
  return { el, size, count, stick, scrollTo, putAside, bringBack }
}

/** The browser's observer of sizes, with the moment it reports left to the test. */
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
  /** Something that is watched got another height. */
  changed(): void {
    this.report()
  }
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

  describe('a list on a screen that is put aside', () => {
    beforeEach(() => {
      Heights.made = []
      vi.stubGlobal('ResizeObserver', Heights)
    })
    afterEach(() => {
      vi.unstubAllGlobals()
    })

    it('keeps the place of a reader further up', async () => {
      const { el, stick, scrollTo, putAside, bringBack } = mountKept(500)
      await stick.scrollToBottom(true)
      await scrollTo(120)
      expect(stick.following).toBe(false)

      await putAside()
      expect(el.isConnected).toBe(false)
      // The browser reports the sizes that are gone: that is no return to the end.
      Heights.made[0].changed()
      Heights.made[1].changed()
      expect(stick.following).toBe(false)

      await bringBack()
      Heights.made[1].changed()
      expect(el.scrollTop).toBe(120)
      expect(stick.following).toBe(false)
    })

    it('is at the end again when it was followed', async () => {
      const { el, size, stick, putAside, bringBack } = mountKept(500)
      await stick.scrollToBottom(true)
      expect(el.scrollTop).toBe(400)

      await putAside()
      Heights.made[1].changed()
      // An answer goes on while the person is elsewhere: nothing to move there.
      size.height = 900
      await stick.scrollToBottom()
      expect(el.scrollTop).toBe(0)

      await bringBack()
      expect(el.scrollTop).toBe(800)
      expect(stick.following).toBe(true)
      // The view that came back from the top is not taken for a move upwards.
      Heights.made[1].changed()
      expect(stick.following).toBe(true)
      expect(el.scrollTop).toBe(800)
    })

    it('goes to the end when that was asked for while it was away', async () => {
      const { el, stick, scrollTo, putAside, bringBack } = mountKept(500)
      await stick.scrollToBottom(true)
      await scrollTo(120)

      await putAside()
      await stick.scrollToBottom(true)
      expect(el.scrollTop).toBe(0)

      await bringBack()
      expect(el.scrollTop).toBe(400)
      expect(stick.following).toBe(true)
    })

    it('reads an empty chat from its top when it comes back', async () => {
      // The welcome is longer than the view, and there is no message.
      const { el, stick, putAside, bringBack } = mountKept(160, 0, true)
      expect(stick.following).toBe(true)

      await putAside()
      await bringBack()
      expect(el.scrollTop).toBe(0)
    })

    it('reads a chat that was emptied meanwhile from its top', async () => {
      const { el, size, count, stick, scrollTo, putAside, bringBack } = mountKept(500, 2, true)
      await stick.scrollToBottom(true)
      await scrollTo(120)

      await putAside()
      // A new chat was started from another screen: the welcome is all there is.
      count.value = 0
      size.height = 160
      await bringBack()

      expect(el.querySelectorAll('p')).toHaveLength(0)
      expect(el.scrollTop).toBe(0)
    })

    it('does not read a list that is in the page without sizes', async () => {
      const { el, size, stick, scrollTo } = mountList(500, 2)
      await stick.scrollToBottom(true)
      await scrollTo(120)
      expect(stick.following).toBe(false)

      // Hidden where it stands: every size is zero, and so is the view.
      size.height = 0
      size.view = 0
      el.scrollTop = 0
      Heights.made[1].changed()
      expect(stick.following).toBe(false)

      size.height = 500
      size.view = 100
      Heights.made[1].changed()
      expect(el.scrollTop).toBe(120)
      expect(stick.following).toBe(false)
    })
  })
})
