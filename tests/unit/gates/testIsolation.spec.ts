import { defineComponent, h, onUnmounted, ref } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, defineStore, getActivePinia, setActivePinia } from 'pinia'
import { describe, expect, it, vi } from 'vitest'

/**
 * A test must not reach into the test after it.
 *
 * A component that stays mounted when its test ends keeps its timers. When one
 * fires during a later test, the old component draws again, and a store
 * function it calls makes its own Pinia the one every `useStore()` without an
 * argument returns. The later test then reads and writes the stores of the
 * earlier test: it found a project that was not its own, or waited for a
 * chat view that never saw its prompt. On a developer machine a test file was
 * over before the first such timer; on a CI runner it was not, so the chat
 * view tests failed there now and then.
 *
 * `tests/unit/setup.ts` unmounts every component and gives the clock back when
 * a test ends, in that order. The pairs below fail when that file is no longer
 * loaded, or when it resets before it unmounts. Each second test depends on
 * the test before it: that is the point.
 */
const useVisits = defineStore('isolation-visits', () => {
  const count = ref(0)
  function visit(): void {
    count.value += 1
  }
  return { count, visit }
})

const TICK_MS = 5

/** Stands in for a view with a timer whose work goes through a store. */
const Ticking = defineComponent({
  setup() {
    const visits = useVisits()
    const timer = setInterval(() => visits.visit(), TICK_MS)
    onUnmounted(() => clearInterval(timer))
    return () => h('p', String(visits.count))
  },
})

/** Stands in for a view that tells a store when it goes, as a pending pairing does. */
const Leaving = defineComponent({
  setup() {
    const visits = useVisits()
    onUnmounted(() => visits.visit())
    return () => h('p', 'here')
  },
})

function realPause(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

describe('test isolation', () => {
  let earlierPinia: ReturnType<typeof createPinia> | null = null

  it('leaves a view with a running timer mounted', async () => {
    earlierPinia = createPinia()
    mount(Ticking, { global: { plugins: [earlierPinia] } })
    await realPause(TICK_MS * 3)
    expect(useVisits(earlierPinia).count).toBeGreaterThan(0)
  })

  it('finds that view gone: its timer is stopped and its stores are out of reach', async () => {
    expect(earlierPinia).not.toBeNull()
    // No test hands its Pinia on: a store asked for without one fails loudly.
    expect(getActivePinia()).toBeUndefined()

    // Asking for a store with a Pinia makes that Pinia the active one, so the
    // earlier store is fetched before this test sets its own.
    const earlierVisits = useVisits(earlierPinia!)
    const own = createPinia()
    setActivePinia(own)
    const before = earlierVisits.count
    await realPause(TICK_MS * 6)

    expect(earlierVisits.count).toBe(before)
    expect(getActivePinia()).toBe(own)
  })

  it('leaves a view mounted that calls a store when it is unmounted', () => {
    earlierPinia = createPinia()
    mount(Leaving, { global: { plugins: [earlierPinia] } })
    expect(useVisits(earlierPinia).count).toBe(0)
  })

  it('finds no Pinia left behind by that goodbye', () => {
    // The view was unmounted first and the state was reset after it. The
    // other way round, its last store call would hand its Pinia to this test.
    expect(getActivePinia()).toBeUndefined()
    expect(useVisits(earlierPinia!).count).toBe(1)
  })

  it('leaves the clock faked', () => {
    vi.useFakeTimers()
    expect(vi.isFakeTimers()).toBe(true)
  })

  it('finds the clock real again', () => {
    expect(vi.isFakeTimers()).toBe(false)
  })
})
