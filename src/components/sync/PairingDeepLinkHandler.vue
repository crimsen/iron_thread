<template>
  <q-dialog v-model="open" @update:model-value="onDialogUpdate">
    <q-card class="glass border-radius-all pairing-request" role="dialog" aria-modal="true" aria-labelledby="pairing-title">
      <q-card-section>
        <div id="pairing-title" class="text-subtitle1 text-weight-bold">{{ t('settings.pairing.requestTitle') }}</div>
        <div class="q-mt-sm">{{ t('settings.pairing.requestBody') }}</div>
        <div v-if="address" class="text-caption q-mt-sm pairing-address">{{ address }}</div>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn flat :label="t('common.cancel')" :disable="busy" @click="discard" />
        <q-btn
          class="glass-btn glass-bg-primary glass-text"
          :label="t('settings.pairing.confirm')"
          :loading="busy"
          :disable="busy"
          @click="confirm"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import { acceptPairing, onPairingDeeplink, takePendingPairing } from 'src/api/sync';

const { t } = useI18n();
const $q = useQuasar();
const code = ref<string | null>(null);
const busy = ref(false);
const open = computed(() => code.value !== null);
const address = computed(() => {
  if (!code.value) return null;
  try {
    return new URL(code.value).searchParams.get('addr') || null;
  } catch {
    return null;
  }
});

let unlisten: (() => void) | undefined;
let stopped = false;
let linkVersion = 0;

onMounted(async () => {
  const versionAtStart = linkVersion;
  const pending = takePendingPairing();
  const stop = await onPairingDeeplink((nextCode) => {
    if (busy.value) return;
    linkVersion += 1;
    code.value = nextCode;
  });
  if (stopped) stop();
  else unlisten = stop;

  const pendingCode = await pending;
  if (!stopped && pendingCode && versionAtStart === linkVersion && !code.value) {
    code.value = pendingCode;
  }
});

onUnmounted(() => {
  stopped = true;
  unlisten?.();
});

function discard() {
  if (!busy.value) code.value = null;
}

function onDialogUpdate(value: boolean) {
  if (!value) discard();
}

async function confirm() {
  const requestedCode = code.value;
  if (!requestedCode || busy.value) return;
  busy.value = true;
  try {
    const paired = await acceptPairing(requestedCode);
    $q.notify({ type: 'positive', message: t('settings.pairing.success', { sas: paired.sas || '' }) });
    code.value = null;
  } catch {
    $q.notify({ type: 'negative', message: t('settings.pairing.failed') });
    code.value = null;
  } finally {
    busy.value = false;
  }
}
</script>

<style scoped lang="scss">
.pairing-request {
  min-width: 320px;
  max-width: 92vw;
}

.pairing-address {
  color: var(--it-text-muted);
  overflow-wrap: anywhere;
}
</style>
