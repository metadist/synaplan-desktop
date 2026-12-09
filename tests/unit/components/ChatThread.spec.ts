import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { messages } from '@/i18n'
import ChatThread from '@/components/ChatThread.vue'

const { openPath, pageHtml } = vi.hoisted(() => ({
  openPath: vi.fn(),
  pageHtml: `<!doctype html><html><body>
  <script>send('https://evil.test/x')</script>
  <p>Hello page</p>
  <img src="https://evil.test/a.png">
</body></html>`,
}))

vi.mock('@/services/tauri', () => ({
  localFileUrl: (path: string) => `asset://local${path}`,
  readOutHtml: async () => pageHtml,
  openPath: (...args: unknown[]) => openPath(...args),
  revealPath: vi.fn(),
}))

describe('ChatThread page artifacts', () => {
  it('previews the page offline and opens the original file from a button', async () => {
    const i18n = createI18n({ legacy: false, locale: 'en', fallbackLocale: 'en', messages })
    const wrapper = mount(ChatThread, {
      props: {
        messages: [
          {
            role: 'assistant',
            content: 'Saved.',
            artifacts: [{ path: '/tmp/out/site.html', name: 'site.html', kind: 'page' }],
          },
        ],
        showStudio: false,
        studioCards: [],
        projectSkills: [],
        showWelcome: false,
        projectLabel: 'Personal',
        agentMode: false,
        showActivity: false,
        activityPhase: 'thinking',
        streamingReply: false,
      },
      global: { plugins: [i18n] },
    })
    await flushPromises()

    const frame = wrapper.get('iframe')
    expect(frame.attributes('sandbox')).toBe('')
    expect(frame.attributes('src')).toBeUndefined()
    const srcdoc = frame.attributes('srcdoc') ?? ''
    expect(srcdoc).toContain('Hello page')
    expect(srcdoc).not.toContain('https://evil.test')
    expect(srcdoc).not.toContain('<script')
    expect(srcdoc).toContain("default-src 'none'")

    await wrapper.get('[data-testid="artifact-open-0"]').trigger('click')
    expect(openPath).toHaveBeenCalledWith('/tmp/out/site.html')
  })
})
