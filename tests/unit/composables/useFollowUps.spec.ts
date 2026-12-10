import { describe, expect, it } from 'vitest'
import { ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'
import { useFollowUps } from '@/composables/useFollowUps'

/** A chat with one exchange, and a `send` that is done a moment later, like the view's. */
function row() {
  const messages = ref<UiMessage[]>([
    { role: 'user', content: 'What is oak?' },
    { role: 'assistant', content: 'A hard wood.' },
  ])
  const sending = ref(false)
  const sent: Array<{ text: string; again: UiMessage | null }> = []
  const send = (text: string, again: UiMessage | null): Promise<void> => {
    sent.push({ text, again })
    return new Promise<void>((done) => setTimeout(done, 0))
  }
  return { messages, sending, sent, ...useFollowUps({ messages, sending, send }) }
}

const contents = (list: UiMessage[]) => list.map((message) => message.content)

describe('useFollowUps', () => {
  it('asks the last question again and names the answer it is to replace', async () => {
    const r = row()
    await r.take(null)
    expect(r.sent).toHaveLength(1)
    expect(r.sent[0].text).toBe('What is oak?')
    expect(r.sent[0].again).toBe(r.messages.value[1])
  })

  it('sends a request as the next message, with no answer to replace', async () => {
    const r = row()
    await r.take('Show that as a table.')
    expect(r.sent).toEqual([{ text: 'Show that as a table.', again: null }])
  })

  it('leaves the chat alone: the old exchange goes where the turn starts, not here', async () => {
    const r = row()
    await r.take(null)
    expect(contents(r.messages.value)).toEqual(['What is oak?', 'A hard wood.'])
  })

  it('does nothing while a turn runs, or without an exchange to ask again', async () => {
    const busy = row()
    busy.sending.value = true
    await busy.take(null)
    await busy.take('Show that as a table.')
    expect(busy.sent).toEqual([])

    const empty = row()
    empty.messages.value = [{ role: 'assistant', content: 'Hello.' }]
    await empty.take(null)
    expect(empty.sent).toEqual([])
  })

  it('takes one pick at a time, and the next one once the first is done', async () => {
    const r = row()
    const first = r.take(null)
    // A second click while the first is still on its way.
    const second = r.take('Show that as a table.')
    await Promise.all([first, second])
    expect(r.sent.map((one) => one.text)).toEqual(['What is oak?'])

    await r.take('Show that as a table.')
    expect(r.sent.map((one) => one.text)).toEqual(['What is oak?', 'Show that as a table.'])
  })
})
