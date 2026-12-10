import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

vi.mock('@/services/tauri', () => ({
  getUiPrefs: vi.fn(),
  setUiPrefs: vi.fn(),
}))

import { useUiStore } from '@/stores/ui'
import * as api from '@/services/tauri'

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

  it('opens a finished website by itself until the person turns that off', async () => {
    // A computer that never saw the setting sends none: the site opens.
    vi.mocked(api.getUiPrefs).mockResolvedValue({
      language: null,
      sidebarCollapsed: false,
      historyCollapsed: false,
    })
    vi.mocked(api.setUiPrefs).mockImplementation(async (prefs) => prefs)
    const ui = useUiStore()
    await ui.loadPrefs()
    expect(ui.sitesStayClosed).toBe(false)

    await ui.setSitesStayClosed(true)

    expect(ui.sitesStayClosed).toBe(true)
    expect(api.setUiPrefs).toHaveBeenLastCalledWith(
      expect.objectContaining({ sitesStayClosed: true }),
    )

    vi.mocked(api.getUiPrefs).mockResolvedValue({
      language: null,
      sidebarCollapsed: false,
      historyCollapsed: false,
      sitesStayClosed: true,
    })
    setActivePinia(createPinia())
    const next = useUiStore()
    await next.loadPrefs()
    expect(next.sitesStayClosed).toBe(true)
  })

  it('opens Models without the help for a plain visit', () => {
    const ui = useUiStore()

    ui.setView('models')

    expect(ui.view).toBe('models')
    expect(ui.takeParrotWish()).toBe(false)
  })
})
