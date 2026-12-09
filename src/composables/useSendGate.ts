import { ref, type Ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'

/** A message on its way out. */
interface Outgoing {
  text: string
  /** The project and the chat it was written in. Another list on screen is another chat. */
  project: string
  chat: UiMessage[]
  /** From the row under an answer, not from the composer: what is typed there stays. */
  aside: boolean
  /** The answer it asks for again. That exchange leaves in the moment this one goes out. */
  again: UiMessage | null
}

/**
 * The way of a message to its turn, from the composer or from the row under
 * an answer. The app may first read what it asks, and may first ask the
 * person about programs. Whatever comes up on the way, the message goes out
 * only into the chat it was written in, a message that does not come from
 * the composer never changes what is typed there, and what the person types
 * while a message is on its way stays theirs.
 */
export function useSendGate(deps: {
  projectId: Readonly<Ref<string>>
  messages: Ref<UiMessage[]>
  input: Ref<string>
  sending: Readonly<Ref<boolean>>
  hasChatModel: Readonly<Ref<boolean>>
  /** The project has skills switched on. */
  agentMode: Readonly<Ref<boolean>>
  /** Agents handed a starter over: the next message is a skill turn. */
  pendingAgent: Ref<boolean>
  executionConsent: Ref<boolean>
  needsFileTools: (text: string) => boolean
  isSiteTurn: (text: string) => Promise<boolean>
  /** Starts the turn. Before it first waits, the message is in the chat and the composer is empty. */
  dispatch: (text: string, useAgent: boolean, allowExec: boolean) => Promise<void>
  keepConsent: () => Promise<void>
  focusComposer: () => void
}) {
  const showConsent = ref(false)
  /**
   * The gate is held for one message: it is being read for what it asks, or
   * the person's yes to programs is being written down. Any other send waits.
   */
  const routing = ref(false)
  /** The message the question about programs is about. */
  let waiting: Outgoing | null = null

  function outgoing(raw: string, aside: boolean, again: UiMessage | null): Outgoing | null {
    const text = raw.trim()
    const project = deps.projectId.value
    const busy = deps.sending.value || routing.value || showConsent.value
    if (!text || busy || !deps.hasChatModel.value || !project) {
      return null
    }
    return { text, project, chat: deps.messages.value, aside, again }
  }

  /**
   * The chat on screen is still the one the message was written in, no turn
   * runs in it, and there is still a Chat model to answer. Asked before
   * anything leaves the chat: a message asked again takes its old answer with
   * it, and without a model no new one would come.
   */
  function stillThere(out: Outgoing): boolean {
    return (
      deps.projectId.value === out.project &&
      deps.messages.value === out.chat &&
      !deps.sending.value &&
      deps.hasChatModel.value
    )
  }

  function goOut(out: Outgoing, useAgent: boolean, allowExec: boolean): Promise<void> {
    const typed = deps.input.value
    const list = out.chat
    // Asked again, the question takes the place of its old answer. The two
    // leave here, where the turn starts, so nothing has to be put back when a
    // message does not go out after all.
    if (
      out.again &&
      list[list.length - 1] === out.again &&
      list[list.length - 2]?.role === 'user'
    ) {
      list.splice(list.length - 2, 2)
    }
    const turn = deps.dispatch(out.text, useAgent, allowExec)
    // The turn empties the composer. What stood there comes back where it is
    // not the message that went out: the message came from the row under an
    // answer, or the person wrote on while it was read or the yes was kept.
    if (out.aside || typed.trim() !== out.text) {
      deps.input.value = typed
    }
    return turn
  }

  /** Done once the message is out, a question to the person came up first, or nothing was sent. */
  async function pass(out: Outgoing | null): Promise<void> {
    if (!out) {
      return
    }
    const skills = deps.agentMode.value || deps.pendingAgent.value
    // A skill turn asks for execution consent once. Naming a file does not:
    // list, read and write need no skill, and run_program stays behind consent.
    if (skills && !deps.executionConsent.value) {
      await askUnlessSite(out)
      return
    }
    const useAgent = skills || deps.needsFileTools(out.text)
    deps.pendingAgent.value = false
    void goOut(out, useAgent, deps.executionConsent.value)
  }

  /** A website is written, not run: its turn goes out without the question about programs. */
  async function askUnlessSite(out: Outgoing): Promise<void> {
    routing.value = true
    let site = false
    try {
      site = await deps.isSiteTurn(out.text)
    } finally {
      routing.value = false
    }
    // A new chat, another chat or another project opened meanwhile: the
    // message is not sent into it.
    if (!stillThere(out)) {
      return
    }
    if (site) {
      // The send reads the message once more. Should it then be no site turn
      // after all, it runs as a skill turn without programs.
      deps.pendingAgent.value = false
      void goOut(out, true, false)
      return
    }
    waiting = out
    showConsent.value = true
  }

  /** What is in the composer. */
  function send(): Promise<void> {
    return pass(outgoing(deps.input.value, false, null))
  }

  /** A text from the row under an answer; `again` is the answer it asks for again. */
  function sendAside(text: string, again: UiMessage | null): Promise<void> {
    return pass(outgoing(text, true, again))
  }

  async function confirmConsent(allow: boolean): Promise<void> {
    const out = waiting
    showConsent.value = false
    waiting = null
    if (!out) {
      return
    }
    if (allow) {
      // The dialog is gone and no turn runs yet: without the hold, a click on
      // the row could bring up a second question, and this turn would start
      // underneath it.
      routing.value = true
      try {
        await deps.keepConsent()
        deps.executionConsent.value = true
      } catch {
        // If persisting fails we still proceed for this turn.
      } finally {
        routing.value = false
      }
    }
    // Asked first: the chat on screen may be another one by now, and a
    // starter that waits there is not this message's to use up.
    if (!stillThere(out)) {
      return
    }
    deps.pendingAgent.value = false
    await goOut(out, true, allow)
  }

  /** Escape or a click beside the card: nothing is sent and the composer keeps its text. */
  function dismissConsent(): void {
    drop()
    deps.focusComposer()
  }

  /** The project changed: a question still open belongs to the one before. */
  function drop(): void {
    showConsent.value = false
    waiting = null
  }

  return { showConsent, routing, send, sendAside, confirmConsent, dismissConsent, drop }
}
