<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { readOutHtml } from '@/services/tauri'
import { staticPagePreview } from '@/lib/pagePreview'

const props = defineProps<{
  path: string
  name: string
}>()

const srcdoc = ref('')

/** Larger pages stay on disk and open from the button, without an inline copy. */
const MAX_PREVIEW_CHARS = 1_500_000

let alive = true

async function load(path: string): Promise<void> {
  srcdoc.value = ''
  try {
    const html = await readOutHtml(path)
    if (!alive || html.length > MAX_PREVIEW_CHARS) return
    srcdoc.value = staticPagePreview(html)
  } catch {
    // The page can still be opened. The preview is optional.
  }
}

onMounted(() => {
  void load(props.path)
})

watch(
  () => props.path,
  (path) => {
    void load(path)
  },
)

onUnmounted(() => {
  alive = false
})
</script>

<template>
  <iframe
    v-if="srcdoc"
    class="artifact-page"
    sandbox=""
    referrerpolicy="no-referrer"
    :srcdoc="srcdoc"
    :title="name"
    @click.stop
  />
</template>
