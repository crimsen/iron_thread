<template>
  <q-card class="glass border-radius-all q-mt-md" flat>
    <q-card-section class="row items-center justify-between q-gutter-sm">
      <div class="text-subtitle1 text-weight-bold">{{ t('settings.pairedDevices.title') }}</div>
      <q-btn
        :label="t('common.add')"
        icon="add"
        no-caps
        unelevated
        color="primary"
        :disable="loading"
        @click="dialogOpen = true"
      />
    </q-card-section>
    <q-card-section class="q-pt-none">
      <div v-if="loading && devices.length === 0" class="row items-center q-gutter-sm" role="status">
        <q-spinner size="20px" />
        <span>{{ t('common.loading') }}</span>
      </div>
      <div v-else-if="devices.length === 0" class="field-caption">
        {{ t('settings.pairedDevices.empty') }}
      </div>
      <q-list v-else separator>
        <q-item v-for="device in devices" :key="device.deviceId">
          <q-item-section>
            <q-item-label>{{ device.name || device.deviceId }}</q-item-label>
            <q-item-label caption>{{ device.deviceId }}</q-item-label>
            <div v-if="device.sas" class="q-mt-sm">
              <span class="field-caption">{{ t('settings.pairedDevices.sasHint') }}</span>
              <div class="paired-sas" :aria-label="t('settings.pairedDevices.sasLabel', { sas: device.sas })">
                {{ device.sas }}
              </div>
            </div>
          </q-item-section>
          <q-item-section side>
            <q-btn
              flat
              round
              icon="delete_outline"
              :aria-label="t('settings.pairedDevices.remove')"
              :disable="loading"
              @click="removeTarget = device"
            />
          </q-item-section>
        </q-item>
      </q-list>
    </q-card-section>
    <PairDialog v-model="dialogOpen" @paired="loadDevices" />
    <q-dialog v-model="confirmOpen">
      <q-card class="glass border-radius-all">
        <q-card-section class="text-subtitle1 text-weight-bold">
          {{ t('settings.pairedDevices.removeTitle') }}
        </q-card-section>
        <q-card-section>{{ t('settings.pairedDevices.removePrompt', { name: removeTarget?.name || removeTarget?.deviceId }) }}</q-card-section>
        <q-card-actions align="right">
          <q-btn flat no-caps :label="t('common.cancel')" @click="confirmOpen = false" />
          <q-btn
            no-caps
            unelevated
            color="negative"
            :label="t('settings.pairedDevices.remove')"
            :loading="removing"
            @click="removeDevice"
          />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-card>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Notify } from 'quasar';
import { useI18n } from 'vue-i18n';
import { listPairedDevices, unpair, type PairedDevice } from 'src/api/sync';
import PairDialog from './PairDialog.vue';

const { t } = useI18n();
const devices = ref<PairedDevice[]>([]);
const loading = ref(false);
const removing = ref(false);
const dialogOpen = ref(false);
const removeTarget = ref<PairedDevice | null>(null);
const confirmOpen = computed({
  get: () => removeTarget.value !== null,
  set: (open: boolean) => { if (!open) removeTarget.value = null; },
});

const loadDevices = async () => {
  loading.value = true;
  try {
    devices.value = (await listPairedDevices()) ?? [];
  } catch {
    Notify.create({ type: 'negative', message: t('settings.pairedDevices.loadFailed') });
  } finally {
    loading.value = false;
  }
};

const removeDevice = async () => {
  if (!removeTarget.value || removing.value) return;
  removing.value = true;
  try {
    await unpair(removeTarget.value.deviceId);
    removeTarget.value = null;
    await loadDevices();
  } catch {
    Notify.create({ type: 'negative', message: t('settings.pairedDevices.removeFailed') });
  } finally {
    removing.value = false;
  }
};

onMounted(loadDevices);
</script>

<style scoped lang="scss">
.paired-sas {
  color: var(--it-nav-active-text);
  font-size: 1.5rem;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.08em;
}
</style>
