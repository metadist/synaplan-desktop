import type { Ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'

/**
 * What the row under the last answer does: ask the same question again, or
 * send one of its short requests as the next message. Neither goes through
 * the composer, so what the person has typed there stays theirs.
 */
export function useFollowUps(deps: {
  messages: Readonly<Ref<UiMessage[]>>
  sending: Readonly<Ref<boolean>>
  /**
   * Sends a text that does not come from the composer. `again` is the answer
   * the text asks for again: it leaves the chat only when the question really
   * goes out. Done once the message is out, or once it is clear that it does
   * not go out now.
   */
  send: (text: string, again: UiMessage | null) => Promise<void>
}) {
  /** One pick at a time: a send may first have to read what the message asks. */
  let taking = false

  /** `null` asks the last question again; a text is sent as the next message. */
  async function take(text: string | null): Promise<void> {
    if (deps.sending.value || taking) {
      return
    }
    taking = true
    try {
      if (text !== null) {
        await deps.send(text, null)
        return
      }
      const list = deps.messages.value
      const answer = list[list.length - 1]
      const question = list[list.length - 2]
      if (answer?.role === 'assistant' && question?.role === 'user') {
        await deps.send(question.content, answer)
      }
    } finally {
      taking = false
    }
  }

  return { take }
}
