<template>
  <q-dialog v-model="open" persistent>
    <q-card class="glass border-radius-all pair-dialog">
      <q-card-section class="row items-center justify-between">
        <div class="text-subtitle1 text-weight-bold">{{ t('settings.pairing.title') }}</div>
        <q-btn flat round icon="close" :aria-label="t('common.close')" @click="open = false" />
      </q-card-section>
      <q-card-section v-if="step === 'choose'" class="column q-gutter-sm q-pt-none">
        <q-btn outline no-caps icon="qr_code_2" :label="t('settings.pairing.showQr')" @click="showQr" />
        <q-btn outline no-caps icon="photo_camera" :label="t('settings.pairing.scanQr')" @click="scanQr" />
      </q-card-section>
      <q-card-section v-else class="column items-center q-gutter-md q-pt-none">
        <div v-if="busy" role="status" class="row items-center q-gutter-sm">
          <q-spinner size="24px" />
          <span>{{ t('common.loading') }}</span>
        </div>
        <template v-if="pairingCompleted">
          <div class="text-subtitle1 text-weight-medium">{{ t('settings.pairing.pairedTitle', { name: pairingName }) }}</div>
          <div class="pair-sas">{{ pairingCompleted.sas.replace(/\D/g, '') }}</div>
          <div class="field-caption">{{ t('settings.pairing.pairedSasHint') }}</div>
          <q-btn color="primary" no-caps :label="t('settings.pairing.confirmCode')" @click="confirmPairing" />
        </template>
        <template v-else-if="qrImage">
          <img class="pair-qr" :src="qrImage" :alt="t('settings.pairing.qrAlt')" />
          <div class="field-caption">{{ t('settings.pairing.scanHint') }}</div>
          <div class="pair-payload">{{ payload }}</div>
          <div v-if="session" class="field-caption">
            {{ session.addr }} · {{ session.fingerprint }}
          </div>
          <q-btn flat no-caps :label="t('settings.pairing.done')" @click="finish" />
        </template>
        <div v-if="message" role="status" class="field-caption">{{ message }}</div>
        <q-btn v-if="step === 'scan' && !busy" flat no-caps :label="t('common.cancel')" @click="step = 'choose'" />
      </q-card-section>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { Notify } from 'quasar';
import { useI18n } from 'vue-i18n';
import { invoke } from '@tauri-apps/api/core';
import { acceptPairing, beginPairing, onPairingCompleted, pairQrPng, type PairSession, type PairingCompleted } from 'src/api/sync';

const props = defineProps<{ modelValue: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: boolean]; paired: [] }>();
const { t } = useI18n();
const open = ref(props.modelValue);
const step = ref<'choose' | 'show' | 'scan'>('choose');
const busy = ref(false);
const qrImage = ref('');
const payload = ref('');
const session = ref<PairSession | null>(null);
const message = ref('');
const pairingCompleted = ref<PairingCompleted | null>(null);
let unlistenPairing: (() => void) | undefined;
const stopPairingListener = () => {
  unlistenPairing?.();
  unlistenPairing = undefined;
};
const pairingName = computed(() => pairingCompleted.value?.name?.trim()
  || (pairingCompleted.value?.platform
    ? t(`settings.pairedDevices.platformNames.${pairingCompleted.value.platform}`, t('settings.pairedDevices.unknownDevice'))
    : t('settings.pairedDevices.unknownDevice')));
watch(() => props.modelValue, (value) => { open.value = value; });
watch(open, (value) => emit('update:modelValue', value));

const reset = () => {
  step.value = 'choose';
  qrImage.value = '';
  payload.value = '';
  session.value = null;
  message.value = '';
  pairingCompleted.value = null;
  stopPairingListener();
};
watch(open, (value) => { if (value) reset(); else stopPairingListener(); });
onUnmounted(stopPairingListener);

const showQr = async () => {
  step.value = 'show';
  busy.value = true;
  try {
    session.value = await beginPairing();
    payload.value = session.value.payload;
    const unlisten = await onPairingCompleted((pairing) => {
      pairingCompleted.value = pairing;
    });
    if (open.value && step.value === 'show') unlistenPairing = unlisten;
    else unlisten();
    qrImage.value = await pairQrPng(payload.value);
  } catch {
    message.value = t('settings.pairing.failed');
  } finally {
    busy.value = false;
  }
};

const scanQr = async () => {
  step.value = 'scan';
  busy.value = true;
  message.value = '';
  try {
    const code = await invoke<string | null>('plugin:qr-scan|scan');
    if (!code) {
      // Cancelled, camera permission denied or no scanner: not an error.
      return;
    }
    if (!code.startsWith('ironthread://pair?')) {
      message.value = t('settings.pairing.noQr');
      return;
    }
    const paired = await acceptPairing(code);
    message.value = t('settings.pairing.success', { sas: paired.sas || '' });
    Notify.create({ type: 'positive', message: message.value });
    emit('paired');
  } catch {
    message.value = t('settings.pairing.failed');
  } finally {
    busy.value = false;
  }
};

const finish = () => {
  stopPairingListener();
  emit('paired');
  open.value = false;
};
const confirmPairing = () => finish();
</script>

<style scoped lang="scss">
.pair-dialog {
  width: min(100%, 480px);
}
.pair-qr {
  width: min(100%, 280px);
  aspect-ratio: 1;
  object-fit: contain;
  border-radius: var(--it-radius-sm);
}
.pair-payload {
  max-width: 100%;
  overflow-wrap: anywhere;
  font-size: 0.75rem;
  color: var(--it-text-secondary);
}
.pair-sas {
  font-size: 2rem;
  font-weight: 600;
  letter-spacing: 0.12em;
  font-variant-numeric: tabular-nums;
}
</style>
