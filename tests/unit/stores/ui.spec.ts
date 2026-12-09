import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

vi.mock('@/services/tauri', () => ({
  getUiPrefs: vi.fn(),
  setUiPrefs: vi.fn(),
}))

import { useUiStore } from '@/stores/ui'

describe('ui store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('carries the wish for help with the models to the Models screen, once', () => {
    const ui = useUiStore()
    expect(ui.takeParrotWish()).toBe(false)

    ui.askParrot()

    expect(ui.view).toBe('models')
    expect(ui.takeParrotWish()).toBe(true)
    // Coming back to Models later does not open the help again.
    expect(ui.takeParrotWish()).toBe(false)
  })

  it('opens Models without the help for a plain visit', () => {
    const ui = useUiStore()

    ui.setView('models')

    expect(ui.view).toBe('models')
    expect(ui.takeParrotWish()).toBe(false)
  })
})
