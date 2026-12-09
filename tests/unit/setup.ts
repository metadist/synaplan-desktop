import { enableAutoUnmount } from '@vue/test-utils'
import { setActivePinia } from 'pinia'
import { afterEach, vi } from 'vitest'

/**
 * What every unit test file gets: a test ends with nothing of it left running.
 *
 * Without this a mounted view outlives its test. Its timers fire during later
 * tests, it draws again, and a store function it calls makes its own Pinia the
 * active one for the whole file. `tests/unit/gates/testIsolation.spec.ts` shows
 * the failure and holds this file in place.
 */

// Vitest runs the `afterEach` hooks of a file last-registered first. The reset
// is registered first so that it runs last: a view that calls a store while it
// is unmounted makes its Pinia the active one once more, and the reset must
// come after that.
afterEach(() => {
  // A test that failed before it gave the clock back must not hand a faked
  // clock to the next test.
  vi.useRealTimers()
  // No test inherits a Pinia. A store asked for without one then fails with
  // Pinia's own message instead of answering from an earlier test.
  setActivePinia(undefined)
})

// Every component a test mounted is unmounted when that test ends. A view
// stops its timers and drops its listeners in `onUnmounted`.
enableAutoUnmount(afterEach)
