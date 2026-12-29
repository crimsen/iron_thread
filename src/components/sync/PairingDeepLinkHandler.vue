<template>
  <q-dialog v-model="open" @update:model-value="onDialogUpdate">
    <q-card
      class="glass border-radius-all pairing-request"
      role="dialog"
      aria-modal="true"
      aria-labelledby="pairing-title"
    >
      <q-card-section>
        <template v-if="pairedDevice">
          <div id="pairing-title" class="text-subtitle1 text-weight-bold">
            {{ t('settings.pairing.pairedTitle', { name: pairingName }) }}
          </div>
          <div class="text-caption q-mt-sm">{{ pairingPlatform }}</div>
          <div
            class="pair-sas q-mt-md"
            :aria-label="
              t('settings.pairing.sasLabel', {
                sas: (pairedDevice.sas?.replace(/\D/g, '') ?? '').split('').join(' '),
              })
            "
          >
            {{ pairedDevice.sas?.replace(/\D/g, '') }}
          </div>
          <div class="text-caption q-mt-sm">{{ t('settings.pairing.pairedSasHint') }}</div>
        </template>
        <template v-else>
          <div id="pairing-title" class="text-subtitle1 text-weight-bold">
            {{ t('settings.pairing.requestTitle') }}
          </div>
          <div class="q-mt-sm">{{ t('settings.pairing.requestBody') }}</div>
        </template>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn
          v-if="pairedDevice"
          class="glass-btn glass-bg-primary glass-text border-radius-all"
          no-caps
          :label="t('settings.pairing.confirmCode')"
          @click="confirmCode"
        />
        <template v-else>
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :label="t('common.cancel')"
            :disable="busy"
            @click="discard"
          />
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            :label="t('settings.pairing.confirm')"
            no-caps
            :loading="busy"
            :disable="busy"
            @click="confirm"
          />
        </template>
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import {
  acceptPairing,
  cancelPairing,
  confirmPairing,
  onPairingCompleted,
  onPairingDeeplink,
  takePendingPairing,
  type PairingCompleted,
  type PairedDevice,
} from 'src/api/sync';

const { t } = useI18n();
const $q = useQuasar();
const code = ref<string | null>(null);
const busy = ref(false);
const pairedDevice = ref<PairedDevice | null>(null);
const open = computed(() => code.value !== null || pairedDevice.value !== null);
const pairingPlatform = computed(() =>
  pairedDevice.value?.platform
    ? t(
        `settings.pairedDevices.platformNames.${pairedDevice.value.platform}`,
        t('settings.pairedDevices.unknownDevice'),
      )
    : t('settings.pairedDevices.unknownDevice'),
);
const pairingName = computed(() => pairedDevice.value?.name?.trim() || pairingPlatform.value);
let unlisten: (() => void) | undefined;
let stopped = false;
let linkVersion = 0;

onMounted(async () => {
  const versionAtStart = linkVersion;
  const pending = takePendingPairing();
  const stopCompleted = await onPairingCompleted((pairing) => {
    code.value = null;
    pairedDevice.value = { ...pairing, confirmed: false };
  });
  if (stopped) stopCompleted();
  else unlistenCompleted = stopCompleted;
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

let unlistenCompleted: (() => void) | undefined;
onUnmounted(() => {
  stopped = true;
  unlisten?.();
  unlistenCompleted?.();
});

function discard() {
  if (!busy.value) {
    const target = pairedDevice.value;
    if (target) void cancelPairing(target.deviceId, target.fingerprint ?? '').catch(() => {});
    code.value = null;
    pairedDevice.value = null;
  }
}

async function confirmCode() {
  const target = pairedDevice.value;
  if (target) {
    try {
      await confirmPairing(target.deviceId, target.fingerprint ?? '');
    } catch {
      $q.notify({ type: 'negative', message: t('settings.pairing.confirmFailed') });
      return;
    }
  }
  code.value = null;
  pairedDevice.value = null;
}

function onDialogUpdate(value: boolean) {
  if (!value) discard();
}

async function confirm() {
  const requestedCode = code.value;
  if (!requestedCode || busy.value) return;
  busy.value = true;
  try {
    pairedDevice.value = await acceptPairing(requestedCode);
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
  max-width: 92vw;
}

.pair-sas {
  color: var(--it-nav-active-text);
  font-size: 2rem;
  font-weight: 600;
  letter-spacing: 0.12em;
  font-variant-numeric: tabular-nums;
}
</style>
