<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import { HOSTED_SERVER, PLANS_PATH } from '@/constants'
import { useConfigStore } from '@/stores/config'
import { useErrorText } from '@/composables/useErrorText'
import { useBrowserConnect } from '@/composables/useBrowserConnect'
import PairManualForm from '@/components/pair/PairManualForm.vue'
import birdDark from '@/assets/single_bird-dark.svg'
import birdLight from '@/assets/single_bird-light.svg'

/**
 * First start, and any start without a key. The main way in is one button:
 * the browser opens, the person signs in (or signs up and chooses a plan)
 * there, and the app picks the key up by itself. A typed pairing code stays
 * available below for a computer whose browser cannot reach this app.
 */
const { t } = useI18n()
const config = useConfigStore()
const errorText = useErrorText()

// The hosted service unless the person connected somewhere else before. The
// dev flag only saves a developer retyping their instance; a shipped build
// never has it.
const address = ref(import.meta.env.VITE_SYNAPLAN_DEV_URL ?? HOSTED_SERVER)
// A pairing code is entered with the server's own address, which is not the
// one the browser is sent to where the web app and the API live apart.
const codeAddress = ref('')
const name = ref('')
const manual = ref(false)
const editServer = ref(false)
const serverField = ref<HTMLInputElement | null>(null)
const error = ref('')
const copied = ref(false)

const connect = useBrowserConnect((status) => config.setStatus(status))
const phase = connect.phase

/** The address without its scheme, as a person would say it. */
const serverName = computed(() => address.value.trim().replace(/^https?:\/\//i, '') || '—')
const refusalText = computed(() => (connect.refusal.value ? errorText(connect.refusal.value) : ''))
const needsPlan = computed(() => connect.refusal.value?.code === 'plan_required')

onMounted(async () => {
  const remembered = config.status?.lastConnectUrl ?? config.status?.lastApiBaseUrl
  if (remembered) {
    address.value = remembered
  }
  codeAddress.value = config.status?.lastApiBaseUrl ?? ''
  try {
    name.value = await api.defaultDeviceName()
  } catch {
    // Leave empty; the server names the computer itself then.
  }
})

/** Show the address field, ready to be typed over. */
async function changeServer(): Promise<void> {
  editServer.value = true
  await nextTick()
  serverField.value?.focus()
  serverField.value?.select()
}

async function startConnect(): Promise<void> {
  if (phase.value !== 'idle') {
    return
  }
  error.value = ''
  copied.value = false
  try {
    await connect.start(address.value, name.value)
  } catch (e) {
    error.value = errorText(e)
    // A wrong address is fixed right here, so show the field.
    if (api.asCommandError(e).code === 'invalid_url') {
      await changeServer()
    }
  }
}

async function openAgain(): Promise<void> {
  error.value = ''
  try {
    await connect.openAgain()
  } catch (e) {
    error.value = errorText(e)
  }
}

async function cancel(): Promise<void> {
  error.value = ''
  await connect.cancel()
}

async function useCode(): Promise<void> {
  if (phase.value !== 'idle') {
    await connect.cancel()
  }
  error.value = ''
  if (!codeAddress.value) {
    codeAddress.value = address.value
  }
  manual.value = true
}

/** The plans of the server this attempt was sent to, whatever the field says now. */
async function seePlans(): Promise<void> {
  try {
    await api.openUrl(new URL(PLANS_PATH, connect.url.value).toString())
  } catch (e) {
    error.value = errorText(e)
  }
}

async function copyLink(): Promise<void> {
  try {
    await navigator.clipboard.writeText(connect.url.value)
    copied.value = true
  } catch {
    // The link stays selectable in its field.
  }
}

function selectAll(event: Event): void {
  const field = event.target as HTMLInputElement
  field.select()
}
</script>

<template>
  <div class="pair-wrap">
    <div class="card pair-card">
      <PairManualForm
        v-if="manual"
        v-model:address="codeAddress"
        v-model:name="name"
        @back="manual = false"
      />

      <div v-else-if="phase === 'connected'" class="center" role="status" data-testid="pair-done">
        <div class="check" aria-hidden="true">
          <svg viewBox="0 0 24 24" width="34" height="34">
            <path d="M5 12.5l4.5 4.5L19 7.5" />
          </svg>
        </div>
        <h1>{{ t('pair.successTitle') }}</h1>
        <p class="muted lead">
          {{
            connect.account.value
              ? t('pair.successBody', { who: connect.account.value })
              : t('pair.successBodyPlain')
          }}
        </p>
      </div>

      <div v-else-if="phase === 'waiting'" data-testid="pair-waiting">
        <div class="center waiting-head">
          <div class="pulse" aria-hidden="true"><span></span><span></span><span></span></div>
          <h1>{{ t('pair.waitingTitle') }}</h1>
          <p class="muted lead">{{ t('pair.waitingIntro') }}</p>
        </div>

        <p v-if="refusalText" class="banner banner-error" role="alert" data-testid="pair-refusal">
          {{ refusalText }}
          <button
            v-if="needsPlan"
            class="btn-link"
            type="button"
            data-testid="pair-plans"
            @click="seePlans"
          >
            {{ t('pair.seePlans') }}
          </button>
        </p>
        <p v-if="error" class="banner banner-error" role="alert">{{ error }}</p>
        <p v-if="!connect.opened.value" class="banner banner-warn" data-testid="pair-not-opened">
          {{ t('pair.notOpened') }}
        </p>

        <p class="muted note center-text">{{ t('pair.waitingPlan') }}</p>

        <div class="actions">
          <button
            class="btn btn-primary"
            type="button"
            data-testid="pair-open-again"
            @click="openAgain"
          >
            {{ t('pair.openAgain') }}
          </button>
          <button class="btn btn-ghost" type="button" data-testid="pair-cancel" @click="cancel">
            {{ t('common.cancel') }}
          </button>
        </div>

        <details class="link" :open="!connect.opened.value">
          <summary>{{ t('pair.linkToggle') }}</summary>
          <p class="muted hint">{{ t('pair.linkHint') }}</p>
          <div class="link-row">
            <input
              class="input"
              type="text"
              readonly
              :value="connect.url.value"
              :aria-label="t('pair.linkHint')"
              data-testid="pair-link"
              @focus="selectAll"
            />
            <button class="btn btn-secondary" type="button" @click="copyLink">
              {{ copied ? t('pair.linkCopied') : t('pair.copyLink') }}
            </button>
          </div>
        </details>

        <button class="btn-link below" type="button" data-testid="pair-use-code" @click="useCode">
          {{ t('pair.useCode') }}
        </button>
      </div>

      <div v-else data-testid="pair-welcome">
        <div class="center">
          <picture class="bird">
            <source media="(prefers-color-scheme: dark)" :srcset="birdLight" />
            <img :src="birdDark" alt="" width="46" height="56" />
          </picture>
          <h1>{{ t('pair.welcomeTitle') }}</h1>
          <p class="muted lead">{{ t('pair.welcomeIntro') }}</p>
        </div>

        <ol class="steps">
          <li><span class="num">1</span>{{ t('pair.stepAccount') }}</li>
          <li><span class="num">2</span>{{ t('pair.stepConnect') }}</li>
          <li><span class="num">3</span>{{ t('pair.stepReady') }}</li>
        </ol>

        <p v-if="config.revoked && !error" class="banner banner-error" role="alert">
          {{ t('errors.unauthorized') }}
        </p>
        <p v-if="error" class="banner banner-error" role="alert">{{ error }}</p>

        <form @submit.prevent="startConnect">
          <div v-if="editServer" class="field">
            <label class="label" for="server">{{ t('pair.addressLabel') }}</label>
            <input
              id="server"
              ref="serverField"
              v-model="address"
              @input="codeAddress = ''"
              class="input"
              type="text"
              inputmode="url"
              autocomplete="off"
              :placeholder="t('pair.addressPlaceholder')"
            />
            <p class="muted hint">{{ t('pair.serverHint') }}</p>
          </div>

          <button
            class="btn btn-primary connect"
            type="submit"
            data-testid="pair-connect"
            :disabled="phase === 'starting'"
          >
            <span v-if="phase === 'starting'" class="spinner"></span>
            <span>{{ phase === 'starting' ? t('pair.connectStarting') : t('pair.connect') }}</span>
          </button>
        </form>
        <p class="muted note center-text">{{ t('pair.newHere') }}</p>

        <p v-if="!editServer" class="server muted">
          <span>{{ t('pair.serverLabel') }}:</span>
          <strong data-testid="pair-server">{{ serverName }}</strong>
          <button
            class="btn-link"
            type="button"
            data-testid="pair-change-server"
            @click="changeServer"
          >
            {{ t('pair.serverChange') }}
          </button>
        </p>

        <button class="btn-link below" type="button" data-testid="pair-use-code" @click="useCode">
          {{ t('pair.useCode') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.pair-wrap {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 1.5rem;
  overflow: auto;
}

.pair-card {
  width: 100%;
  max-width: 440px;
  padding: 1.8rem;
}

h1 {
  font-size: 1.5rem;
}

.center {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
}

.center-text {
  text-align: center;
}

.waiting-head {
  margin-bottom: 1.1rem;
}

.bird {
  display: block;
  margin-bottom: 0.9rem;
}

.lead {
  margin: 0.5rem 0 0;
  font-size: 0.92rem;
}

.steps {
  list-style: none;
  margin: 1.3rem 0 1.2rem;
  padding: 0.75rem 0.9rem;
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
  border-radius: var(--radius-sm);
  background: var(--accent-soft);
  font-size: 0.9rem;
}

.steps li {
  display: flex;
  align-items: center;
  gap: 0.65rem;
}

.num {
  flex: none;
  width: 1.5rem;
  height: 1.5rem;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-contrast);
  font-size: 0.78rem;
  font-weight: 700;
}

.banner {
  margin: 0 0 0.9rem;
}

.banner .btn-link {
  display: block;
  margin-top: 0.3rem;
  font-weight: 600;
}

.connect {
  width: 100%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  padding: 0.75rem 1rem;
  font-size: 1rem;
}

.note {
  margin: 0.6rem 0 0;
  font-size: 0.83rem;
}

.server {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 0.4rem;
  margin: 1.3rem 0 0;
  font-size: 0.83rem;
}

.server strong {
  color: var(--txt);
  font-weight: 600;
  overflow-wrap: anywhere;
}

.hint {
  margin: 0;
  font-size: 0.76rem;
}

.below {
  display: block;
  margin: 0.9rem auto 0;
  font-size: 0.83rem;
}

.actions {
  display: flex;
  justify-content: center;
  gap: 0.6rem;
  margin: 1.1rem 0 0;
}

.link {
  margin: 1.2rem 0 0;
  font-size: 0.83rem;
}

.link summary {
  cursor: pointer;
  color: var(--txt-secondary);
}

.link-row {
  display: flex;
  gap: 0.5rem;
  margin-top: 0.4rem;
}

.link-row .input {
  min-width: 0;
  font-size: 0.8rem;
}

.link-row .btn {
  flex: none;
}

/* Waiting: three dots that take turns. */
.pulse {
  display: flex;
  gap: 0.45rem;
  margin-bottom: 1rem;
}

.pulse span {
  width: 0.7rem;
  height: 0.7rem;
  border-radius: 50%;
  background: var(--accent);
  animation: pulse 1.2s ease-in-out infinite;
}

.pulse span:nth-child(2) {
  animation-delay: 0.2s;
}

.pulse span:nth-child(3) {
  animation-delay: 0.4s;
}

@keyframes pulse {
  0%,
  80%,
  100% {
    opacity: 0.25;
    transform: scale(0.8);
  }
  40% {
    opacity: 1;
    transform: scale(1);
  }
}

/* Connected: the mark draws itself once. */
.check {
  width: 4rem;
  height: 4rem;
  margin-bottom: 1rem;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--ok);
  animation: pop 0.35s ease-out;
}

.check path {
  fill: none;
  /* The card colour: white on the dark green of the light theme, dark on the
     light green of the dark theme. */
  stroke: var(--bg-card);
  stroke-width: 2.6;
  stroke-linecap: round;
  stroke-linejoin: round;
  stroke-dasharray: 24;
  stroke-dashoffset: 24;
  animation: draw 0.4s 0.2s ease-out forwards;
}

@keyframes pop {
  from {
    transform: scale(0.6);
    opacity: 0;
  }
  to {
    transform: scale(1);
    opacity: 1;
  }
}

@keyframes draw {
  to {
    stroke-dashoffset: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .pulse span,
  .check {
    animation: none;
  }

  .check path {
    animation: none;
    stroke-dashoffset: 0;
  }
}
</style>
