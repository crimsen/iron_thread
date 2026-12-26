<template>
  <q-page class="settings-page q-pa-md">
    <h1 class="page-title q-my-none">{{ t('settings.title') }}</h1>

    <!-- Darstellung -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.appearance') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-md">
        <div>
          <div class="field-caption q-mb-xs">{{ t('settings.theme') }}</div>
          <q-btn-toggle
            v-model="settings.theme"
            spread
            no-caps
            unelevated
            toggle-color="primary"
            :options="themeOptions"
            @update:model-value="onThemeChange"
          />
        </div>
        <q-select
          v-model="settings.locale"
          :options="languageOptions"
          emit-value
          map-options
          :label="t('settings.language')"
          @update:model-value="onLocaleChange"
        />
      </q-card-section>
    </q-card>

    <!-- Einheiten & Währung -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.units') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-md">
        <q-select
          v-model="settings.lengthUnit"
          :options="unitOptions"
          emit-value
          map-options
          :label="t('settings.lengthUnit')"
          @update:model-value="persist"
        />
        <q-select
          v-model="settings.widthUnit"
          :options="unitOptions"
          emit-value
          map-options
          :label="t('settings.widthUnit')"
          @update:model-value="persist"
        />
        <q-select
          v-model="settings.currency"
          :options="currencyOptions"
          emit-value
          map-options
          :label="t('settings.currency')"
          @update:model-value="persist"
        />
      </q-card-section>
    </q-card>

    <!-- Fotos -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.media') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <q-select
          v-model="settings.photoQuality"
          :options="photoQualityOptions"
          emit-value
          map-options
          :label="t('settings.photoQuality')"
          @update:model-value="persist"
        />
        <div class="field-caption">{{ t('settings.photoQualityHint') }}</div>
      </q-card-section>
    </q-card>

    <!-- Stoffe -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.fabrics') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <q-toggle
          v-model="settings.autoDeleteUnusedFabrics"
          :label="t('settings.autoDeleteUnusedFabrics')"
          @update:model-value="persist"
        />
        <div class="field-caption">{{ t('settings.autoDeleteUnusedFabricsHint') }}</div>
      </q-card-section>
    </q-card>

    <!-- Backup & Wiederherstellung -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.backup') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <div class="field-caption">{{ t('settings.backupHint') }}</div>
        <q-btn
          :label="t('settings.backupCreate')"
          icon="backup"
          no-caps
          unelevated
          color="primary"
          :loading="backupRunning"
          :disable="backupRunning"
          @click="createBackup"
        />
        <div v-if="backupRunning" class="column q-gutter-xs">
          <div class="field-caption">{{ backupPhaseLabel }}</div>
          <q-linear-progress
            :indeterminate="backupTotalBytes === 0"
            :value="backupTotalBytes === 0 ? undefined : backupCurrentBytes / backupTotalBytes"
            color="primary"
            track-color="rgba(125,125,125,0.2)"
            rounded
          />
        </div>
      </q-card-section>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
/**
 * Settings page: theme, language, units (length/width), currency and photo quality.
 * Changes apply immediately and are persisted via `@tauri-apps/plugin-store`.
 */
import { computed, onUnmounted, ref } from 'vue';
import { Notify, useQuasar } from 'quasar';
import { useI18n } from 'vue-i18n';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { ThemeMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import { applySystemBarIcons } from 'src/utils/systemBars';
import { exportBackup, shareFile } from 'src/utils';

const $q = useQuasar();
const { t, locale } = useI18n();
const settings = useSettingsStore();

const themeOptions = computed(() => [
  { label: t('settings.themeLight'), value: 'light' },
  { label: t('settings.themeDark'), value: 'dark' },
  { label: t('settings.themeSystem'), value: 'system' },
]);

const languageOptions = [
  { label: 'Deutsch', value: 'de' },
  { label: 'English', value: 'en-US' },
];

const unitOptions = [
  { label: 'm', value: 'm' },
  { label: 'cm', value: 'cm' },
  { label: 'in', value: 'in' },
];

const currencyOptions = [
  { label: '€ EUR', value: 'EUR' },
  { label: '$ USD', value: 'USD' },
  { label: '£ GBP', value: 'GBP' },
  { label: 'CHF', value: 'CHF' },
];

const photoQualityOptions = computed(() => [
  { label: t('settings.photoQualityOriginal'), value: 'original' },
  { label: t('settings.photoQualityHigh'), value: 'high' },
  { label: t('settings.photoQualityMedium'), value: 'medium' },
  { label: t('settings.photoQualityLow'), value: 'low' },
]);

const applyTheme = (mode: ThemeMode) => {
  $q.dark.set(mode === 'dark' ? true : mode === 'light' ? false : 'auto');
};

const persist = () => {
  void saveSettings({ ...settings });
};

const onThemeChange = () => {
  applyTheme(settings.theme);
  void applySystemBarIcons(settings.theme);
  persist();
};

const onLocaleChange = () => {
  locale.value = settings.locale;
  persist();
};

// ── Backup ──────────────────────────────────────────────────────────────────
type BackupPhase = 'snapshot' | 'media' | 'settings' | 'archive';

const backupRunning = ref(false);
const backupPhase = ref<BackupPhase>('snapshot');
const backupCurrentBytes = ref(0);
const backupTotalBytes = ref(0);
let unlistenProgress: (() => void) | null = null;

const backupPhaseLabel = computed(() => {
  const labels: Record<BackupPhase, string> = {
    snapshot: t('settings.backupPhaseSnapshot'),
    media: t('settings.backupPhaseMedia'),
    settings: t('settings.backupPhaseSettings'),
    archive: t('settings.backupPhaseArchive'),
  };
  return labels[backupPhase.value];
});

const createBackup = async () => {
  if (backupRunning.value) return;
  backupRunning.value = true;
  backupPhase.value = 'snapshot';
  backupCurrentBytes.value = 0;
  backupTotalBytes.value = 0;

  try {
    const { listen } = await import('@tauri-apps/api/event');
    unlistenProgress = await listen<{
      phase: BackupPhase;
      currentBytes: number;
      totalBytes: number;
    }>('backup-progress', ({ payload }) => {
      backupPhase.value = payload.phase;
      backupCurrentBytes.value = payload.currentBytes;
      backupTotalBytes.value = payload.totalBytes;
    });

    const path = await exportBackup();
    await shareFile(path);
    Notify.create({ type: 'positive', message: t('settings.backupReady') });
  } catch (e) {
    console.warn('createBackup failed', e);
    Notify.create({ type: 'negative', message: t('settings.backupFailed') });
  } finally {
    unlistenProgress?.();
    unlistenProgress = null;
    backupRunning.value = false;
  }
};

onUnmounted(() => unlistenProgress?.());
</script>

<style lang="scss" scoped>
.settings-page {
  max-width: 720px;
  margin: 0 auto;
}
.page-title {
  font-size: 1.6rem;
  font-weight: 700;
  color: var(--it-text);
}
.field-caption {
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--it-text-muted);
}
</style>
