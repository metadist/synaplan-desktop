<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import { staticPagePreview } from '@/lib/pagePreview'

/**
 * A website a turn built: a small preview of its first page, its pages, and
 * the one button that opens it in the browser.
 *
 * Whether a site may open is the app's rule (`mayOpen`). The card never works
 * it out itself: it shows what the app read from disk, and names what is in
 * the way file by file. The preview is static and offline, like the one of a
 * single page.
 */
const props = defineProps<{
  /** The path of the card: the site's first page, or its folder. */
  path: string
  /** The site's title as the turn left it, shown until the app has read it. */
  name: string
  index: number
}>()

const emit = defineEmits<{ failed: [error: unknown] }>()

const { t } = useI18n()

/** Larger pages stay on disk and open from the button, without an inline copy. */
const MAX_PREVIEW_CHARS = 1_500_000
/** How many pages, and how many findings of one kind, the card lists. */
const LISTED = 5

const site = ref<api.SiteView | null>(null)
const gone = ref(false)
const srcdoc = ref('')
const opening = ref(false)

let alive = true
let reading = 0

async function load(path: string): Promise<void> {
  reading += 1
  const mine = reading
  srcdoc.value = ''
  try {
    const view = await api.readSite(path)
    if (!alive || mine !== reading) return
    site.value = view
    gone.value = false
  } catch {
    if (!alive || mine !== reading) return
    site.value = null
    gone.value = true
    return
  }
  try {
    const html = await api.readSitePreview(path)
    if (!alive || mine !== reading || html.length > MAX_PREVIEW_CHARS) return
    srcdoc.value = staticPagePreview(html)
  } catch {
    // The site can still be opened. The preview is optional.
  }
}

const title = computed(() => site.value?.title.trim() || props.name)
const pages = computed(() => site.value?.pages.slice(0, LISTED) ?? [])
const morePages = computed(() => Math.max(0, (site.value?.pages.length ?? 0) - LISTED))
const broken = computed(() => site.value?.broken.slice(0, LISTED) ?? [])
const remote = computed(() => site.value?.remote.slice(0, LISTED) ?? [])
const moreFindings = computed(() => {
  const view = site.value
  if (!view) return 0
  return Math.max(0, view.broken.length - LISTED) + Math.max(0, view.remote.length - LISTED)
})
/** The files that hold script. The app has not read what it does. */
const scripted = computed(() => (site.value?.script ?? []).slice(0, LISTED).join(', '))
/** The files that ask for script as a module, which a browser loads from no folder. */
const modules = computed(() => (site.value?.modules ?? []).slice(0, LISTED).join(', '))
/** Nothing else is in the way, and still a page is not locked. */
const onlyUnsealed = computed(() => {
  const view = site.value
  return (
    !!view &&
    !view.mayOpen &&
    !view.sealed &&
    view.index !== null &&
    view.broken.length === 0 &&
    view.remote.length === 0
  )
})

async function open(): Promise<void> {
  if (opening.value) return
  opening.value = true
  try {
    // The app locks and reads the files as they are now. Its answer says
    // whether the site opened, and what is in the way when it did not.
    site.value = await api.openSite(props.path)
  } catch (error) {
    emit('failed', error)
  } finally {
    opening.value = false
  }
}

async function reveal(): Promise<void> {
  try {
    await api.revealPath(site.value?.index ?? site.value?.folder ?? props.path)
  } catch (error) {
    emit('failed', error)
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
  <div class="site-card" :data-testid="`site-card-${index}`">
    <iframe
      v-if="srcdoc"
      class="site-preview"
      sandbox=""
      referrerpolicy="no-referrer"
      :srcdoc="srcdoc"
      :title="title"
    />
    <div class="site-head">
      <span class="site-title">{{ title }}</span>
      <span v-if="site" class="muted site-count" data-testid="site-count">
        {{ t('chat.site.pages', { count: site.pages.length }, site.pages.length) }}
      </span>
    </div>

    <p v-if="gone" class="site-note" data-testid="site-gone">{{ t('errors.site_missing') }}</p>

    <template v-else-if="site">
      <ul v-if="pages.length" class="site-pages" data-testid="site-pages">
        <li v-for="page in pages" :key="page.file">
          <span>{{ page.title || page.file }}</span>
          <span v-if="page.title" class="muted site-file">{{ page.file }}</span>
        </li>
        <li v-if="morePages > 0" class="muted">
          {{ t('chat.site.more', { count: morePages }) }}
        </li>
      </ul>

      <p v-if="site.mayOpen" class="site-note" data-testid="site-ready">
        {{ t('chat.site.ready') }}
      </p>
      <div v-else class="site-blocked" role="status" data-testid="site-blocked">
        <p class="site-note">{{ t('chat.site.blocked') }}</p>
        <ul class="site-findings">
          <li v-if="!site.index">{{ t('chat.site.noIndex') }}</li>
          <li v-for="(link, at) in broken" :key="`broken-${at}`">
            {{ t('chat.site.broken', { page: link.page, target: link.target }) }}
          </li>
          <li v-for="(use, at) in remote" :key="`remote-${at}`">
            {{ t('chat.site.remote', { file: use.file, found: use.found }) }}
          </li>
          <li v-if="moreFindings > 0" class="muted">
            {{ t('chat.site.more', { count: moreFindings }) }}
          </li>
          <li v-if="onlyUnsealed">{{ t('chat.site.unsealed') }}</li>
        </ul>
        <p class="muted site-hint">{{ t('chat.site.fixHint') }}</p>
      </div>
      <p v-if="scripted" class="muted site-hint" role="status" data-testid="site-script">
        {{ t('chat.site.script', { files: scripted }) }}
      </p>
      <p v-if="modules" class="muted site-hint" role="status" data-testid="site-modules">
        {{ t('chat.site.modules', { files: modules }) }}
      </p>

      <div class="site-actions">
        <button
          class="btn btn-primary"
          type="button"
          :disabled="!site.mayOpen || opening"
          :data-testid="`site-open-${index}`"
          @click="open"
        >
          {{ t('chat.site.open') }}
        </button>
        <button
          class="btn-link"
          type="button"
          :data-testid="`site-reveal-${index}`"
          @click="reveal"
        >
          {{ t('chat.reveal') }}
        </button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.site-card {
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
  width: min(640px, 100%);
  padding: 0.7rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg-card);
}

.site-preview {
  width: 100%;
  height: 360px;
  border: 0;
  border-radius: var(--radius);
  background: var(--bg);
}

.site-head {
  display: flex;
  align-items: baseline;
  gap: 0.6rem;
}

.site-title {
  flex: 1;
  font-size: 0.95rem;
  font-weight: 600;
  overflow-wrap: anywhere;
}

.site-count,
.site-file,
.site-hint {
  font-size: 0.78rem;
}

.site-pages,
.site-findings {
  margin: 0;
  padding-left: 1.1rem;
  font-size: 0.86rem;
}

.site-file {
  margin-left: 0.5rem;
}

.site-findings li {
  overflow-wrap: anywhere;
}

.site-note,
.site-hint {
  margin: 0;
  font-size: 0.86rem;
}

.site-blocked {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
  padding: 0.55rem 0.65rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--bg);
}

.site-actions {
  display: flex;
  align-items: center;
  gap: 0.9rem;
}
</style>
