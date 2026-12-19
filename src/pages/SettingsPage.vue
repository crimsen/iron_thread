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
  </q-page>
</template>

<script setup lang="ts">
/**
 * Settings page: theme, language, units (length/width), currency and photo quality.
 * Changes apply immediately and are persisted via `@tauri-apps/plugin-store`.
 */
import { computed } from 'vue';
import { useQuasar } from 'quasar';
import { useI18n } from 'vue-i18n';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { ThemeMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import { applySystemBarIcons } from 'src/utils/systemBars';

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
