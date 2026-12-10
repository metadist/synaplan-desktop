import { nextTick, ref, type Ref } from 'vue'
import type { ResearchDraft } from '@/lib/researchRun'

export interface ResearchStartChoice {
  depth: string
  web: boolean
  files: boolean
}

/** The Research chip: the same message box, with the extra choices under it. */
export function useResearchComposer(deps: { input: Ref<string>; focusComposer: () => void }) {
  const researchOn = ref(false)
  const researchCompose = ref<ResearchDraft | null>(null)
  const researchRef = ref<{
    start: (request: ResearchStartChoice & { question: string }) => Promise<boolean>
  } | null>(null)

  function focus(): void {
    void nextTick(() => deps.focusComposer())
  }

  function openResearch(): void {
    researchOn.value = true
    focus()
  }

  function toggleResearch(): void {
    researchOn.value = !researchOn.value
    if (researchOn.value) {
      focus()
    }
  }

  async function beginResearch(choice: ResearchStartChoice): Promise<void> {
    const started = await researchRef.value?.start({ question: deps.input.value, ...choice })
    if (started) {
      deps.input.value = ''
    }
  }

  return {
    researchOn,
    researchCompose,
    researchRef,
    openResearch,
    toggleResearch,
    beginResearch,
  }
}
