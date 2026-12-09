import type { UnlistenFn } from '@tauri-apps/api/event'
import * as api from '@/services/tauri'

export interface AgentTurnDeps {
  appendAssistantText: (text: string) => void
  finishTurn: () => void
  onStreamError: (error: api.StreamError) => void
}

/**
 * The skill turn's stream: its text, its end and its failure. `useStreamTurn`
 * starts the turn and takes the steps of both kinds of turn (`turn://step`);
 * both share one assistant bubble.
 */
export function useAgentTurn(deps: AgentTurnDeps) {
  async function listen(): Promise<UnlistenFn[]> {
    return [
      await api.onAgentText((text) => deps.appendAssistantText(text)),
      await api.onAgentDone(() => deps.finishTurn()),
      await api.onAgentError((error) => deps.onStreamError(error)),
    ]
  }

  return { listen }
}
