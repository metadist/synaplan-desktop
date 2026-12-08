<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '@/services/tauri'
import { useConfigStore } from '@/stores/config'
import { useErrorText } from '@/composables/useErrorText'

/**
 * The typed way to connect: a pairing code made on the Synaplan web page, or
 * for recovery a key that already exists. The first-run screen offers this
 * below "Connect this computer" for a computer whose browser cannot reach it.
 */
const address = defineModel<string>('address', { required: true })
const name = defineModel<string>('name', { required: true })
const emit = defineEmits<{ back: [] }>()

const { t } = useI18n()
const config = useConfigStore()
const errorText = useErrorText()

const code = ref('')
const apiKey = ref('')
const showAdvanced = ref(false)
const submitting = ref(false)
const error = ref('')

async function submit(run: () => Promise<api.Status>): Promise<void> {
  error.value = ''
  submitting.value = true
  try {
    config.setStatus(await run())
  } catch (e) {
    error.value = errorText(e)
  } finally {
    submitting.value = false
  }
}

function submitPair(): Promise<void> {
  return submit(() => api.pair(address.value, code.value, name.value))
}

function submitKey(): Promise<void> {
  return submit(() => api.pairWithKey(address.value, apiKey.value))
}
</script>

<template>
  <div>
    <h1>{{ t('pair.title') }}</h1>
    <p class="muted intro">{{ t('pair.intro') }}</p>

    <p v-if="error" class="banner banner-error" role="alert">{{ error }}</p>

    <form v-if="!showAdvanced" @submit.prevent="submitPair">
      <div class="field">
        <label class="label" for="address">{{ t('pair.addressLabel') }}</label>
        <input
          id="address"
          v-model="address"
          class="input"
          type="text"
          inputmode="url"
          autocomplete="off"
          :placeholder="t('pair.addressPlaceholder')"
        />
        <p class="muted hint">{{ t('pair.addressHint') }}</p>
      </div>
      <div class="field">
        <label class="label" for="code">{{ t('pair.codeLabel') }}</label>
        <input
          id="code"
          v-model="code"
          class="input code-input"
          type="text"
          autocomplete="off"
          autocapitalize="characters"
          spellcheck="false"
          :placeholder="t('pair.codePlaceholder')"
        />
      </div>
      <div class="field">
        <label class="label" for="name">{{ t('pair.nameLabel') }}</label>
        <input
          id="name"
          v-model="name"
          class="input"
          type="text"
          :placeholder="t('pair.namePlaceholder')"
        />
      </div>
      <button class="btn btn-primary submit" type="submit" :disabled="submitting">
        <span v-if="submitting" class="spinner"></span>
        <span>{{ submitting ? t('pair.submitting') : t('pair.submit') }}</span>
      </button>
    </form>

    <form v-else @submit.prevent="submitKey">
      <div class="field">
        <label class="label" for="address2">{{ t('pair.addressLabel') }}</label>
        <input
          id="address2"
          v-model="address"
          class="input"
          type="text"
          inputmode="url"
          autocomplete="off"
          :placeholder="t('pair.addressPlaceholder')"
        />
      </div>
      <div class="field">
        <label class="label" for="key">{{ t('pair.keyLabel') }}</label>
        <input
          id="key"
          v-model="apiKey"
          class="input"
          type="password"
          autocomplete="off"
          spellcheck="false"
          :placeholder="t('pair.keyPlaceholder')"
        />
        <span class="muted hint">{{ t('pair.keyHint') }}</span>
      </div>
      <button class="btn btn-primary submit" type="submit" :disabled="submitting">
        <span v-if="submitting" class="spinner"></span>
        <span>{{ submitting ? t('pair.submitting') : t('pair.keySubmit') }}</span>
      </button>
    </form>

    <div class="links">
      <!-- A request on its way still stores its key, so the form stays until it is back. -->
      <button
        class="btn-link"
        type="button"
        data-testid="pair-back"
        :disabled="submitting"
        @click="emit('back')"
      >
        {{ t('common.back') }}
      </button>
      <button
        class="btn-link"
        type="button"
        data-testid="pair-advanced"
        :disabled="submitting"
        @click="showAdvanced = !showAdvanced"
      >
        {{ showAdvanced ? t('pair.useCode') : t('pair.advancedToggle') }}
      </button>
    </div>
  </div>
</template>

<style scoped>
h1 {
  font-size: 1.5rem;
}

.intro {
  margin: 0.4rem 0 1.2rem;
  font-size: 0.88rem;
}

.banner {
  margin: 0 0 0.9rem;
}

.code-input {
  letter-spacing: 0.12em;
  text-transform: uppercase;
  font-variant-numeric: tabular-nums;
}

.submit {
  width: 100%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  margin-top: 0.3rem;
}

.hint {
  margin: 0;
  font-size: 0.76rem;
}

.links {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  margin-top: 1rem;
  font-size: 0.83rem;
}

.links .btn-link:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
</style>
