<template>
  <q-dialog v-model="open" persistent>
    <q-card class="glass border-radius-all pair-dialog">
      <q-card-section class="row items-center justify-between">
        <div class="text-subtitle1 text-weight-bold">{{ t('settings.pairing.title') }}</div>
        <q-btn flat round icon="close" :aria-label="t('common.close')" @click="open = false" />
      </q-card-section>
      <q-card-section v-if="step === 'choose'" class="column q-gutter-sm q-pt-none">
        <q-btn
          class="glass-btn glass-text border-radius-all"
          no-caps
          icon="qr_code_2"
          :label="t('settings.pairing.showQr')"
          @click="showQr"
        />
        <q-btn
          v-if="!isNativeDesktop()"
          class="glass-btn glass-text border-radius-all"
          no-caps
          icon="photo_camera"
          :label="t('settings.pairing.scanQr')"
          @click="scanQr"
        />
        <q-btn
          class="glass-btn glass-text border-radius-all"
          no-caps
          icon="keyboard"
          data-pair-action="enterCode"
          :label="t('settings.pairing.enterCode')"
          @click="step = 'code'"
        />
      </q-card-section>
      <q-card-section v-else class="column items-center q-gutter-md q-pt-none">
        <div v-if="busy" role="status" class="row items-center q-gutter-sm">
          <q-spinner size="24px" />
          <span>{{ t('common.loading') }}</span>
        </div>
        <template v-if="pairingCompleted">
          <div class="text-subtitle1 text-weight-medium">
            {{ t('settings.pairing.pairedTitle', { name: pairingName }) }}
          </div>
          <div
            class="pair-sas"
            :aria-label="
              t('settings.pairing.sasLabel', {
                sas: pairingCompleted.sas.replace(/\D/g, '').split('').join(' '),
              })
            "
          >
            {{ pairingCompleted.sas.replace(/\D/g, '') }}
          </div>
          <div class="field-caption">{{ t('settings.pairing.pairedSasHint') }}</div>
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            no-caps
            :label="t('settings.pairing.confirmCode')"
            @click="confirmCode"
          />
        </template>
        <template v-else-if="qrImage">
          <div class="pair-qr-frame">
            <div class="pair-qr-mark">
              <img src="/icons/favicon-128x128.png" :alt="t('settings.pairing.logoAlt')" />
            </div>
            <img class="pair-qr" :src="qrImage" :alt="t('settings.pairing.qrAlt')" />
          </div>
          <div class="field-caption">{{ t('settings.pairing.scanHint') }}</div>
          <q-input
            class="full-width"
            :model-value="payload"
            readonly
            dense
            outlined
            data-pair-code="payload"
            :label="t('settings.pairing.codeLabel')"
            @focus="selectAll"
          />
          <div class="field-caption">{{ t('settings.pairing.codeAlternative') }}</div>
          <q-btn
            class="glass-btn glass-text border-radius-all"
            no-caps
            :label="t('settings.pairing.done')"
            @click="finish"
          />
        </template>
        <template v-else-if="step === 'code'">
          <q-input
            v-model="codeInput"
            class="full-width"
            type="textarea"
            autogrow
            dense
            outlined
            data-pair-code="input"
            :label="t('settings.pairing.codeLabel')"
          />
          <div class="field-caption">{{ t('settings.pairing.codeHint') }}</div>
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all"
            no-caps
            data-pair-action="pair"
            :label="t('settings.pairing.pairNow')"
            :disable="!codeInput.trim()"
            @click="submitCode"
          />
        </template>
        <div v-if="message" role="status" class="field-caption">{{ message }}</div>
        <q-btn
          v-if="(step === 'scan' || step === 'code') && !busy"
          class="glass-btn glass-text border-radius-all"
          no-caps
          :label="t('common.cancel')"
          @click="abortStep"
        />
      </q-card-section>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Notify } from 'quasar';
import { invoke } from '@tauri-apps/api/core';
import {
  acceptPairing,
  beginPairing,
  cancelPairing,
  confirmPairing,
  onPairingCompleted,
  pairQrPng,
  type PairSession,
  type PairingCompleted,
} from 'src/api/sync';
import { isNativeDesktop } from 'src/utils/nativeDesktop';

const props = defineProps<{ modelValue: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: boolean]; paired: [] }>();
const { t } = useI18n();
const open = ref(props.modelValue);
const step = ref<'choose' | 'show' | 'scan' | 'code'>('choose');
const busy = ref(false);
const qrImage = ref('');
const payload = ref('');
const codeInput = ref('');
const session = ref<PairSession | null>(null);
const message = ref('');
const pairingCompleted = ref<PairingCompleted | null>(null);
let unlistenPairing: (() => void) | undefined;
const stopPairingListener = () => {
  unlistenPairing?.();
  unlistenPairing = undefined;
};
const pairingName = computed(
  () =>
    pairingCompleted.value?.name?.trim() ||
    (pairingCompleted.value?.platform
      ? t(
          `settings.pairedDevices.platformNames.${pairingCompleted.value.platform}`,
          t('settings.pairedDevices.unknownDevice'),
        )
      : t('settings.pairedDevices.unknownDevice')),
);
watch(
  () => props.modelValue,
  (value) => {
    open.value = value;
  },
);
watch(open, (value) => emit('update:modelValue', value));

const reset = () => {
  step.value = 'choose';
  qrImage.value = '';
  payload.value = '';
  codeInput.value = '';
  session.value = null;
  message.value = '';
  pairingCompleted.value = null;
  stopPairingListener();
};
/** Verwirft eine noch offene, unbestätigte Kopplung (Server löscht nur offene). */
const cancelPending = async () => {
  const target = pairingCompleted.value;
  // Ohne Kennung gibt es nichts abzubrechen (bestätigt oder neuer Versuch).
  if (target?.pendingSince == null) return;
  try {
    await cancelPairing(target.deviceId, target.fingerprint, target.pendingSince);
  } catch {
    // Nicht so tun, als wäre verworfen worden (z. B. veralteter Versuch).
    Notify.create({ type: 'negative', message: t('settings.pairing.cancelFailed') });
  }
};

/**
 * Verlässt den SAS-Schritt ohne Bestätigung: die offene Kopplung wird verworfen,
 * sonst überlebt die unbestätigte Zeile bis zum nächsten App-Start. Nach einem
 * erfolgreichen Bestätigen ist `pairingCompleted` bereits geleert — dann gibt es
 * nichts abzubrechen.
 */
const abortStep = () => {
  if (!pairingCompleted.value) {
    step.value = 'choose';
    return;
  }
  void cancelPending();
  // Schon abgebrochen: der Schließen-Watcher darf nicht erneut abbrechen.
  pairingCompleted.value = null;
  open.value = false;
};
watch(open, (value) => {
  if (value) reset();
  else {
    void cancelPending();
    stopPairingListener();
  }
});
onUnmounted(stopPairingListener);

const showQr = async () => {
  step.value = 'show';
  busy.value = true;
  try {
    session.value = await beginPairing();
    payload.value = session.value.payload;
    const unlisten = await onPairingCompleted(() => {
      emit('paired');
      open.value = false;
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
    await applyCode(code);
  } catch {
    message.value = t('settings.pairing.failed');
  } finally {
    busy.value = false;
  }
};

/** Accept a pairing code that was scanned or pasted by the user. */
const applyCode = async (code: string) => {
  if (!code.startsWith('ironthread://pair?')) {
    message.value = t('settings.pairing.noQr');
    return;
  }
  const paired = await acceptPairing(code);
  // Der Fingerprint ist Teil der Freigabe; fehlt er, ist die Antwort unbrauchbar.
  if (!paired.fingerprint) throw new Error('pair_accept ohne Fingerprint');
  // Wurde der Dialog währenddessen geschlossen, den gerade entstandenen Versuch
  // sofort verwerfen — sonst bleibt eine offene Zeile bis zum nächsten Start.
  if (!open.value) {
    if (paired.pendingSince != null)
      void cancelPairing(paired.deviceId, paired.fingerprint, paired.pendingSince).catch(
        () => {},
      );
    return;
  }
  pairingCompleted.value = {
    deviceId: paired.deviceId,
    name: paired.name,
    platform: paired.platform,
    sas: paired.sas || '',
    fingerprint: paired.fingerprint,
    pendingSince: paired.pendingSince,
  };
  emit('paired');
};

/**
 * Pair by pasting the code the other device shows. The only path on platforms
 * without a camera scanner (Windows/Linux/macOS), and a fallback everywhere else.
 */
const submitCode = async () => {
  const code = codeInput.value.trim();
  if (!code || busy.value) return;
  busy.value = true;
  message.value = '';
  try {
    await applyCode(code);
  } catch {
    message.value = t('settings.pairing.failed');
  } finally {
    busy.value = false;
  }
};

/** Select the whole code on focus so it can be copied with one keystroke. */
const selectAll = (event: Event) => {
  const target = event.target as HTMLInputElement | HTMLTextAreaElement | null;
  target?.select();
};

const finish = () => {
  stopPairingListener();
  emit('paired');
  open.value = false;
};

/** Erst der bestätigte SAS gibt die Kopplung frei. */
const confirmCode = async () => {
  const target = pairingCompleted.value;
  if (target?.pendingSince != null) {
    try {
      await confirmPairing(target.deviceId, target.fingerprint, target.pendingSince);
    } catch {
      message.value = t('settings.pairing.confirmFailed');
      return;
    }
  }
  // Bestätigt: beim Schließen nicht mehr als offen verwerfen.
  pairingCompleted.value = null;
  finish();
};
</script>

<style scoped lang="scss">
.pair-dialog {
  width: min(100%, 480px);
}
.pair-qr-frame {
  position: relative;
  width: min(100%, 280px);
  aspect-ratio: 1;
  padding: 12px;
  border-radius: var(--it-radius-lg);
  background: #fff;
  box-shadow: var(--it-shadow-sm);
}
.pair-qr {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.pair-qr-mark {
  position: absolute;
  z-index: 1;
  top: 50%;
  left: 50%;
  display: grid;
  width: 15%;
  aspect-ratio: 1;
  place-items: center;
  padding: 5px;
  transform: translate(-50%, -50%);
  border-radius: var(--it-radius-sm);
  background: #fff;
}
.pair-qr-mark img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.pair-sas {
  font-size: 2rem;
  font-weight: 600;
  letter-spacing: 0.12em;
  font-variant-numeric: tabular-nums;
}
</style>
