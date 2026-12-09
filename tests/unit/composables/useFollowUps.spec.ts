import { describe, expect, it } from 'vitest'
import { ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'
import { useFollowUps } from '@/composables/useFollowUps'

/** A chat with one exchange, and a `send` that behaves like the view's. */
function chat(options: { goesOut?: boolean; draft?: string; readsFirst?: boolean } = {}) {
  const messages = ref<UiMessage[]>([
    { role: 'user', content: 'What is oak?' },
    { role: 'assistant', content: 'A hard wood.' },
  ])
  const input = ref(options.draft ?? '')
  const sending = ref(false)
  const sent: string[] = []
  const goOut = (): void => {
    if (options.goesOut === false) {
      return
    }
    const text = input.value
    sent.push(text)
    messages.value.push({ role: 'user', content: text })
    input.value = ''
    sending.value = true
  }
  // In a project with skills the view first reads what the message asks.
  const send = (): Promise<void> | void =>
    options.readsFirst ? new Promise<void>((done) => setTimeout(done, 0)).then(goOut) : goOut()
  return { messages, input, sending, sent, ...useFollowUps({ messages, input, sending, send }) }
}

const contents = (list: UiMessage[]) => list.map((message) => message.content)

describe('useFollowUps', () => {
  it('asks the last question again in place of its answer', async () => {
    const c = chat()
    await c.take(null)
    expect(c.sent).toEqual(['What is oak?'])
    expect(contents(c.messages.value)).toEqual(['What is oak?'])
  })

  it('sends a request as the next message and keeps the exchange', async () => {
    const c = chat()
    await c.take('Show that as a table.')
    expect(c.sent).toEqual(['Show that as a table.'])
    expect(contents(c.messages.value)).toEqual([
      'What is oak?',
      'A hard wood.',
      'Show that as a table.',
    ])
  })

  it('keeps the answer when the question does not go out', async () => {
    // No model is set, or the person is asked something first.
    const c = chat({ goesOut: false })
    await c.take(null)
    expect(c.sent).toEqual([])
    expect(contents(c.messages.value)).toEqual(['What is oak?', 'A hard wood.'])
  })

  it('gives back what the person had typed once the turn is out', async () => {
    const c = chat({ draft: 'half a thought' })
    await c.take('Show that as a table.')
    expect(c.sent).toEqual(['Show that as a table.'])
    expect(c.input.value).toBe('half a thought')

    const again = chat({ draft: 'half a thought' })
    await again.take(null)
    expect(again.sent).toEqual(['What is oak?'])
    expect(again.input.value).toBe('half a thought')
  })

  it('does nothing while a turn runs, or without an exchange to ask again', async () => {
    const busy = chat()
    busy.sending.value = true
    await busy.take(null)
    await busy.take('Show that as a table.')
    expect(busy.sent).toEqual([])

    const empty = chat()
    empty.messages.value = [{ role: 'assistant', content: 'Hello.' }]
    await empty.take(null)
    expect(empty.sent).toEqual([])
    expect(contents(empty.messages.value)).toEqual(['Hello.'])
  })

  it('waits for a send that first reads the message, and takes one pick at a time', async () => {
    const c = chat({ readsFirst: true, draft: 'half a thought' })
    const first = c.take(null)
    // A second click while the first is still on its way.
    const second = c.take('Show that as a table.')
    await Promise.all([first, second])

    // The answer was replaced, not kept beside the question asked again.
    expect(c.sent).toEqual(['What is oak?'])
    expect(contents(c.messages.value)).toEqual(['What is oak?'])
    expect(c.input.value).toBe('half a thought')
  })

  it('puts the answer back when a send that reads first sends nothing', async () => {
    const c = chat({ readsFirst: true, goesOut: false })
    await c.take(null)
    expect(contents(c.messages.value)).toEqual(['What is oak?', 'A hard wood.'])
  })
})
