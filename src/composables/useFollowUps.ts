import type { Ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'

/**
 * What the row under the last answer does: ask the same question again, or
 * send one of its short requests as the next message.
 */
export function useFollowUps(deps: {
  messages: Ref<UiMessage[]>
  input: Ref<string>
  sending: Ref<boolean>
  /** Done once the message is out, or once it is clear that it does not go out now. */
  send: () => Promise<void> | void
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
      await (text === null ? askAgain() : sendAs(text))
    } finally {
      taking = false
    }
  }

  async function sendAs(text: string): Promise<void> {
    const draft = deps.input.value
    deps.input.value = text
    await deps.send()
    restoreDraft(draft)
  }

  async function askAgain(): Promise<void> {
    const list = deps.messages.value
    const answer = list[list.length - 1]
    const question = list[list.length - 2]
    if (answer?.role !== 'assistant' || question?.role !== 'user') {
      return
    }
    const draft = deps.input.value
    // The old answer leaves only when the question really goes out again.
    const earlier = list.splice(list.length - 2, 2)
    deps.input.value = question.content
    await deps.send()
    if (!deps.sending.value) {
      deps.messages.value.push(...earlier)
    }
    restoreDraft(draft)
  }

  /**
   * What the person had typed stays theirs. A turn that went out cleared the
   * field; one that did not (it waits for an answer of the person first)
   * keeps the text it will send.
   */
  function restoreDraft(draft: string): void {
    if (deps.sending.value) {
      deps.input.value = draft
    }
  }

  return { take }
}
