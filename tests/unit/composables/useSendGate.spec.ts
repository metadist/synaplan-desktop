import { describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'
import type { UiMessage } from '@/composables/useChatActivity'
import { useSendGate } from '@/composables/useSendGate'

interface Setup {
  /** The project has skills switched on. */
  skills?: boolean
  /** The person already answered the question about programs. */
  consent?: boolean
  /** What reading the message finds. */
  site?: boolean
  model?: boolean
  /** What the person has typed in the composer. */
  typed?: string
}

/** A chat with one exchange, and a turn that starts the way the view's does. */
function gate(setup: Setup = {}) {
  const projectId = ref('p1')
  const messages = ref<UiMessage[]>([
    { role: 'user', content: 'What is oak?' },
    { role: 'assistant', content: 'A hard wood.' },
  ])
  const input = ref(setup.typed ?? '')
  const sending = ref(false)
  const executionConsent = ref(setup.consent === true)
  const pendingAgent = ref(false)
  const sent: Array<{ text: string; useAgent: boolean; allowExec: boolean }> = []
  let reading: Array<() => void> = []
  const isSiteTurn = vi.fn(
    () => new Promise<boolean>((done) => reading.push(() => done(setup.site === true))),
  )
  // Before a turn first waits, the message is in the chat and the composer is empty.
  const dispatch = vi.fn(async (text: string, useAgent: boolean, allowExec: boolean) => {
    sent.push({ text, useAgent, allowExec })
    messages.value.push({ role: 'user', content: text })
    input.value = ''
    sending.value = true
  })
  /** Set by a test to decide when the yes is written down. */
  const writing: { done: (() => void) | null; slow: boolean } = { done: null, slow: false }
  const keepConsent = vi.fn(() =>
    writing.slow
      ? new Promise<void>((done) => {
          writing.done = done
        })
      : Promise.resolve(),
  )
  const focusComposer = vi.fn()
  /** What the composer held each time a dictation was ended. */
  const takesDropped: string[] = []
  const dropTake = vi.fn(() => {
    takesDropped.push(input.value)
  })
  const hasChatModel = ref(setup.model !== false)
  const made = useSendGate({
    projectId,
    messages,
    input,
    sending,
    hasChatModel,
    agentMode: ref(setup.skills === true),
    pendingAgent,
    executionConsent,
    needsFileTools: (text) => text.includes('.csv'),
    isSiteTurn,
    dispatch,
    keepConsent,
    focusComposer,
    dropTake,
  })
  /** The app has read what the message asks. */
  const read = (): void => {
    reading.forEach((done) => done())
    reading = []
  }
  /** Run a send to its end, reading included. */
  const through = async (going: Promise<void>): Promise<void> => {
    read()
    await going
  }
  return {
    ...made,
    projectId,
    messages,
    input,
    sending,
    hasChatModel,
    executionConsent,
    pendingAgent,
    sent,
    isSiteTurn,
    keepConsent,
    focusComposer,
    takesDropped,
    read,
    through,
    writing,
  }
}

const contents = (list: UiMessage[]) => list.map((message) => message.content)
const EXCHANGE = ['What is oak?', 'A hard wood.']

describe('useSendGate', () => {
  describe('from the composer', () => {
    it('sends what is typed as a plain turn and reads nothing first', async () => {
      const g = gate({ typed: '  And beech?  ' })
      await g.send()
      expect(g.sent).toEqual([{ text: 'And beech?', useAgent: false, allowExec: false }])
      expect(g.isSiteTurn).not.toHaveBeenCalled()
      expect(g.input.value).toBe('')
    })

    it('gives a message that names a file its file tools, without a question', async () => {
      const g = gate({ typed: 'Read prices.csv' })
      await g.send()
      expect(g.sent).toEqual([{ text: 'Read prices.csv', useAgent: true, allowExec: false }])
      expect(g.showConsent.value).toBe(false)
    })

    it('sends nothing without a text, without a model, or while a turn runs', async () => {
      const blank = gate({ typed: '   ' })
      await blank.send()
      const noModel = gate({ typed: 'And beech?', model: false })
      await noModel.send()
      const busy = gate({ typed: 'And beech?' })
      busy.sending.value = true
      await busy.send()
      expect([...blank.sent, ...noModel.sent, ...busy.sent]).toEqual([])
      expect(noModel.input.value).toBe('And beech?')
    })

    it('runs a skill turn with programs once the person has said yes', async () => {
      const g = gate({ typed: 'Chart it', skills: true, consent: true })
      await g.send()
      expect(g.sent).toEqual([{ text: 'Chart it', useAgent: true, allowExec: true }])
      expect(g.isSiteTurn).not.toHaveBeenCalled()
    })

    it('asks about programs before the first skill turn, and sends on the answer', async () => {
      const yes = gate({ typed: 'Chart it', skills: true })
      await yes.through(yes.send())
      expect(yes.showConsent.value).toBe(true)
      expect(yes.sent).toEqual([])
      expect(yes.input.value).toBe('Chart it')
      await yes.confirmConsent(true)
      expect(yes.keepConsent).toHaveBeenCalledTimes(1)
      expect(yes.executionConsent.value).toBe(true)
      expect(yes.showConsent.value).toBe(false)
      expect(yes.sent).toEqual([{ text: 'Chart it', useAgent: true, allowExec: true }])

      const no = gate({ typed: 'Chart it', skills: true })
      await no.through(no.send())
      await no.confirmConsent(false)
      expect(no.keepConsent).not.toHaveBeenCalled()
      expect(no.sent).toEqual([{ text: 'Chart it', useAgent: true, allowExec: false }])
    })

    it('sends nothing when the question is dismissed, and the text stays', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      await g.through(g.send())
      g.dismissConsent()
      expect(g.showConsent.value).toBe(false)
      expect(g.focusComposer).toHaveBeenCalledTimes(1)
      expect(g.input.value).toBe('Chart it')
      // The answer of a dialog that is gone sends nothing either.
      await g.confirmConsent(true)
      expect(g.sent).toEqual([])
    })

    it('asks nothing about programs before a website turn', async () => {
      const g = gate({ typed: 'Build a website for a bakery', skills: true, site: true })
      g.pendingAgent.value = true
      await g.through(g.send())
      expect(g.showConsent.value).toBe(false)
      expect(g.sent).toEqual([
        { text: 'Build a website for a bakery', useAgent: true, allowExec: false },
      ])
      expect(g.pendingAgent.value).toBe(false)
    })

    it('lets no other message pass while the yes is written down', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      await g.through(g.send())
      g.writing.slow = true
      const answered = g.confirmConsent(true)
      // The dialog is gone and the turn has not started.
      expect(g.showConsent.value).toBe(false)
      expect(g.routing.value).toBe(true)

      // A click on the row in that moment: no second question, nothing sent.
      await g.sendAside('Show that as a table.', null)
      expect(g.isSiteTurn).toHaveBeenCalledTimes(1)
      expect(g.showConsent.value).toBe(false)
      expect(g.sent).toEqual([])

      g.writing.done?.()
      await answered
      expect(g.routing.value).toBe(false)
      expect(g.sent).toEqual([{ text: 'Chart it', useAgent: true, allowExec: true }])
    })

    it('keeps what the person writes while the message is read', async () => {
      const g = gate({ typed: 'Build a website for a bakery', skills: true, site: true })
      const going = g.send()
      // The app still reads the message, and the composer is the person's.
      g.input.value = 'And a logo, please'
      await g.through(going)
      expect(g.sent.map((turn) => turn.text)).toEqual(['Build a website for a bakery'])
      expect(g.input.value).toBe('And a logo, please')
    })

    it('keeps what the person writes while the yes is written down', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      await g.through(g.send())
      g.writing.slow = true
      const answered = g.confirmConsent(true)
      g.input.value = 'Chart it, and add a legend'
      g.writing.done?.()
      await answered
      expect(g.sent.map((turn) => turn.text)).toEqual(['Chart it'])
      expect(g.input.value).toBe('Chart it, and add a legend')
    })

    it('leaves the composer empty when the person emptied it on the way', async () => {
      const g = gate({ typed: 'Build a website for a bakery', skills: true, site: true })
      const going = g.send()
      g.input.value = ''
      await g.through(going)
      expect(g.sent).toHaveLength(1)
      expect(g.input.value).toBe('')
    })

    it('empties the composer of a message that went out as it stood there', async () => {
      const g = gate({ typed: '  Build a website for a bakery ', skills: true, site: true })
      await g.through(g.send())
      expect(g.sent).toHaveLength(1)
      expect(g.input.value).toBe('')
    })

    it('opens the gate again when the yes cannot be written down', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      g.keepConsent.mockRejectedValueOnce(new Error('disk full'))
      await g.through(g.send())
      await g.confirmConsent(true)
      expect(g.routing.value).toBe(false)
      // The turn still runs, and the question comes again next time.
      expect(g.sent).toEqual([{ text: 'Chart it', useAgent: true, allowExec: true }])
      expect(g.executionConsent.value).toBe(false)
    })

    it('lets a second send wait while the first is read', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      const first = g.send()
      expect(g.routing.value).toBe(true)
      await g.send()
      expect(g.isSiteTurn).toHaveBeenCalledTimes(1)
      await g.through(first)
      expect(g.routing.value).toBe(false)
      // The question is open now: a further send waits for its answer.
      await g.send()
      expect(g.isSiteTurn).toHaveBeenCalledTimes(1)
    })
  })

  describe('a chat or project that changed on the way', () => {
    it('does not send a message into a chat it was not written in', async () => {
      const g = gate({ typed: 'Build a website for a bakery', skills: true, site: true })
      const going = g.send()
      g.messages.value = []
      await g.through(going)
      expect(g.sent).toEqual([])
      expect(g.messages.value).toEqual([])
    })

    it('does not send a message into another project', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      const going = g.send()
      g.projectId.value = 'p2'
      await g.through(going)
      expect(g.sent).toEqual([])
      expect(g.showConsent.value).toBe(false)
    })

    it('drops the answer to the question when the chat changed while it was kept', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      await g.through(g.send())
      const answered = g.confirmConsent(true)
      // The yes is being written down; the person starts a new chat.
      g.messages.value = []
      await answered
      expect(g.sent).toEqual([])
      expect(g.messages.value).toEqual([])
    })

    it('leaves the starter of another chat alone when an old yes arrives late', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      g.writing.slow = true
      await g.through(g.send())
      const answered = g.confirmConsent(true)
      // While the yes is written down, the person opens a new chat and Agents
      // hands that chat a starter.
      g.messages.value = []
      g.pendingAgent.value = true
      g.writing.done?.()
      await answered
      expect(g.sent).toEqual([])
      expect(g.pendingAgent.value).toBe(true)

      // The starter then runs as the skill turn it is, with the yes that was kept.
      g.input.value = 'Make the invoice'
      await g.send()
      expect(g.sent).toEqual([{ text: 'Make the invoice', useAgent: true, allowExec: true }])
      expect(g.pendingAgent.value).toBe(false)
    })

    it('closes the question with the project it was asked in', async () => {
      const g = gate({ typed: 'Chart it', skills: true })
      await g.through(g.send())
      g.drop()
      expect(g.showConsent.value).toBe(false)
      await g.confirmConsent(true)
      expect(g.sent).toEqual([])
    })
  })

  describe('from the row under an answer', () => {
    it('sends the text and leaves what the person has typed', async () => {
      const g = gate({ typed: 'half a thought' })
      await g.sendAside('Show that as a table.', null)
      expect(g.sent.map((one) => one.text)).toEqual(['Show that as a table.'])
      expect(g.input.value).toBe('half a thought')
      expect(contents(g.messages.value)).toEqual([...EXCHANGE, 'Show that as a table.'])
    })

    it('leaves what is typed when nothing goes out', async () => {
      const g = gate({ typed: 'half a thought', model: false })
      await g.sendAside('Show that as a table.', null)
      expect(g.sent).toEqual([])
      expect(g.input.value).toBe('half a thought')
    })

    it('leaves what is typed through the question about programs, whatever the answer', async () => {
      const yes = gate({ typed: 'half a thought', skills: true })
      await yes.through(yes.sendAside('Show that as a table.', null))
      expect(yes.showConsent.value).toBe(true)
      expect(yes.input.value).toBe('half a thought')
      await yes.confirmConsent(true)
      expect(yes.sent.map((one) => one.text)).toEqual(['Show that as a table.'])
      expect(yes.input.value).toBe('half a thought')

      const away = gate({ typed: 'half a thought', skills: true })
      await away.through(away.sendAside('Show that as a table.', null))
      away.dismissConsent()
      expect(away.sent).toEqual([])
      expect(away.input.value).toBe('half a thought')
    })

    it('asks a question again in place of its answer', async () => {
      const g = gate({ typed: 'half a thought' })
      await g.sendAside('What is oak?', g.messages.value[1])
      expect(g.sent.map((one) => one.text)).toEqual(['What is oak?'])
      expect(contents(g.messages.value)).toEqual(['What is oak?'])
      expect(g.input.value).toBe('half a thought')
    })

    it('keeps the answer until the question really goes out again', async () => {
      const g = gate({ skills: true })
      await g.through(g.sendAside('What is oak?', g.messages.value[1]))
      // The person is asked about programs first: nothing has left the chat.
      expect(contents(g.messages.value)).toEqual(EXCHANGE)
      await g.confirmConsent(false)
      expect(contents(g.messages.value)).toEqual(['What is oak?'])

      const away = gate({ skills: true })
      await away.through(away.sendAside('What is oak?', away.messages.value[1]))
      away.dismissConsent()
      expect(contents(away.messages.value)).toEqual(EXCHANGE)

      const noModel = gate({ model: false })
      await noModel.sendAside('What is oak?', noModel.messages.value[1])
      expect(contents(noModel.messages.value)).toEqual(EXCHANGE)
    })

    it('keeps the answer when the Chat model went away on the way', async () => {
      // While the message is read.
      const read = gate({ typed: 'half a thought', skills: true, site: true })
      const going = read.sendAside('What is oak?', read.messages.value[1])
      read.hasChatModel.value = false
      await read.through(going)
      expect(read.sent).toEqual([])
      expect(contents(read.messages.value)).toEqual(EXCHANGE)
      expect(read.input.value).toBe('half a thought')

      // While the person is asked about programs.
      const asked = gate({ skills: true })
      await asked.through(asked.sendAside('What is oak?', asked.messages.value[1]))
      expect(asked.showConsent.value).toBe(true)
      asked.hasChatModel.value = false
      await asked.confirmConsent(true)
      expect(asked.sent).toEqual([])
      expect(contents(asked.messages.value)).toEqual(EXCHANGE)
      expect(asked.showConsent.value).toBe(false)

      // With a model again, the question goes out as before.
      asked.hasChatModel.value = true
      await asked.sendAside('What is oak?', asked.messages.value[1])
      expect(contents(asked.messages.value)).toEqual(['What is oak?'])
    })

    it('puts nothing of one project into the chat of another', async () => {
      const g = gate({ typed: 'half a thought', skills: true, site: true })
      const before = g.messages.value
      const going = g.sendAside('What is oak?', g.messages.value[1])
      // The person switches the project while the message is read.
      g.projectId.value = 'p2'
      g.messages.value = []
      g.input.value = ''
      await g.through(going)
      expect(g.sent).toEqual([])
      expect(g.messages.value).toEqual([])
      expect(g.input.value).toBe('')
      expect(contents(before)).toEqual(EXCHANGE)
    })

    it('replaces only the last exchange', async () => {
      const g = gate()
      const old = g.messages.value[1]
      g.messages.value.push(
        { role: 'user', content: 'And beech?' },
        { role: 'assistant', content: 'Also hard.' },
      )
      await g.sendAside('What is oak?', old)
      expect(contents(g.messages.value)).toEqual([
        ...EXCHANGE,
        'And beech?',
        'Also hard.',
        'What is oak?',
      ])
    })
  })

  describe('changing the last message', () => {
    it('puts the message into the composer and keeps the chat as it is', () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      expect(g.editing.value).toBe(true)
      expect(g.input.value).toBe('What is oak?')
      expect(g.focusComposer).toHaveBeenCalledTimes(1)
      expect(contents(g.messages.value)).toEqual(EXCHANGE)
      expect(g.sent).toEqual([])
    })

    it('sends the changed message in place of the old one and its answer', async () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      g.input.value = 'What is beech?'
      await g.send()
      expect(g.sent).toEqual([{ text: 'What is beech?', useAgent: false, allowExec: false }])
      expect(contents(g.messages.value)).toEqual(['What is beech?'])
      // What was typed before the change is back.
      expect(g.input.value).toBe('half a thought')
      expect(g.editing.value).toBe(false)
    })

    it('lets the message be on cancel, and gives back what was typed', () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      g.input.value = 'What is bee'
      g.cancelEdit()
      expect(g.editing.value).toBe(false)
      expect(g.input.value).toBe('half a thought')
      expect(g.focusComposer).toHaveBeenCalledTimes(2)
      expect(contents(g.messages.value)).toEqual(EXCHANGE)
      // The next message is a new one.
      g.input.value = 'And beech?'
      void g.send()
      expect(contents(g.messages.value)).toEqual([...EXCHANGE, 'And beech?'])
    })

    it('ends a dictation before the composer gets another text', async () => {
      // A take writes the text it began in back with every word it hears.
      const g = gate({ typed: 'half a thought' })
      g.edit()
      // Ended while the composer still held what was typed, words of the take included.
      expect(g.takesDropped).toEqual(['half a thought'])
      g.input.value = 'What is beech, dictated'
      g.cancelEdit()
      // And again before the typed text came back.
      expect(g.takesDropped).toEqual(['half a thought', 'What is beech, dictated'])
      expect(g.input.value).toBe('half a thought')

      // A change that ends by itself ends the take too.
      g.edit()
      g.messages.value = []
      await nextTick()
      expect(g.takesDropped).toHaveLength(4)

      // An Edit that changes nothing leaves a take alone.
      g.sending.value = true
      g.edit()
      g.cancelEdit()
      expect(g.takesDropped).toHaveLength(4)
    })

    it('has nothing to change without an answer to a message, or while the chat is busy', async () => {
      const empty = gate()
      empty.messages.value = []
      empty.edit()
      const open = gate()
      open.messages.value = [{ role: 'user', content: 'What is oak?' }]
      open.edit()
      const greeting = gate()
      greeting.messages.value = [{ role: 'assistant', content: 'Hello.' }]
      greeting.edit()
      const running = gate()
      running.sending.value = true
      running.edit()
      for (const g of [empty, open, greeting, running]) {
        expect(g.editing.value).toBe(false)
        expect(g.input.value).toBe('')
      }

      // While a message is read, and while the person is asked about programs.
      const read = gate({ typed: 'Chart it', skills: true })
      const going = read.send()
      read.edit()
      expect(read.editing.value).toBe(false)
      expect(read.input.value).toBe('Chart it')
      await read.through(going)
      expect(read.showConsent.value).toBe(true)
      read.edit()
      expect(read.editing.value).toBe(false)
    })

    it('keeps what was typed first when the change is asked for twice', () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      g.input.value = 'What is beech?'
      g.edit()
      expect(g.input.value).toBe('What is beech?')
      g.cancelEdit()
      expect(g.input.value).toBe('half a thought')
    })

    it('stays a change through the question about programs', async () => {
      const g = gate({ typed: 'half a thought', skills: true })
      g.edit()
      g.input.value = 'Chart the oak prices'
      await g.through(g.send())
      // Asked first: nothing has moved, and the changed text is still in the composer.
      expect(g.showConsent.value).toBe(true)
      expect(contents(g.messages.value)).toEqual(EXCHANGE)
      expect(g.input.value).toBe('Chart the oak prices')
      expect(g.editing.value).toBe(true)

      // Dismissed, it is still the message being changed.
      g.dismissConsent()
      expect(g.editing.value).toBe(true)
      expect(g.input.value).toBe('Chart the oak prices')
      // Cancel is not taken while the person is asked.
      await g.through(g.send())
      g.cancelEdit()
      expect(g.editing.value).toBe(true)

      await g.confirmConsent(false)
      expect(contents(g.messages.value)).toEqual(['Chart the oak prices'])
      expect(g.input.value).toBe('half a thought')
      expect(g.editing.value).toBe(false)
    })

    it('does not call back a changed message that is already on its way', async () => {
      const g = gate({ typed: '', skills: true, site: true })
      g.edit()
      g.input.value = 'Build a website about oak'
      const going = g.send()
      g.cancelEdit()
      expect(g.editing.value).toBe(true)
      await g.through(going)
      expect(contents(g.messages.value)).toEqual(['Build a website about oak'])
      expect(g.editing.value).toBe(false)
    })

    it('ends the change when another chat is on screen', async () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      g.input.value = 'What is beech?'
      g.messages.value = [
        { role: 'user', content: 'Another chat' },
        { role: 'assistant', content: 'Its answer.' },
      ]
      await nextTick()
      expect(g.editing.value).toBe(false)
      expect(g.input.value).toBe('half a thought')
      // What is sent now is a new message of the chat on screen.
      g.input.value = 'And here?'
      await g.send()
      expect(contents(g.messages.value)).toEqual(['Another chat', 'Its answer.', 'And here?'])
    })

    it('ends the change when another message becomes the last one', async () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      await g.sendAside('Show that as a table.', null)
      await nextTick()
      expect(g.editing.value).toBe(false)
      expect(g.input.value).toBe('half a thought')
      expect(contents(g.messages.value)).toEqual([...EXCHANGE, 'Show that as a table.'])
    })

    it('ends the change with the project, before its draft is put away', () => {
      const g = gate({ typed: 'half a thought' })
      g.edit()
      g.drop()
      expect(g.editing.value).toBe(false)
      expect(g.input.value).toBe('half a thought')
    })

    it('keeps what the person writes while the changed message is read', async () => {
      const g = gate({ typed: 'half a thought', skills: true, site: true })
      g.edit()
      g.input.value = 'Build a website about oak'
      const going = g.send()
      g.input.value = 'And one about beech'
      await g.through(going)
      expect(contents(g.messages.value)).toEqual(['Build a website about oak'])
      expect(g.input.value).toBe('And one about beech')
    })
  })
})
