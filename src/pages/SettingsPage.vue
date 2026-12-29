<template>
  <q-page class="settings-page page-content">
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
            dense
            flat
            spread
            no-caps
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
        <q-select
          v-if="showOrientation"
          v-model="settings.orientation"
          data-test="orientation"
          :options="orientationOptions"
          emit-value
          map-options
          :label="t('settings.orientation')"
          @update:model-value="onOrientationChange"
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
        {{ t('settings.listOptions') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <q-toggle
          v-model="settings.foldersEnabled"
          :label="t('settings.foldersEnabled')"
          @update:model-value="persist"
        />
        <q-toggle
          v-model="settings.rememberFilters"
          :label="t('settings.rememberFilters')"
          @update:model-value="persist"
        />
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

    <!-- Updates (Windows desktop only) -->
    <template v-if="updaterSupported">
      <q-card class="glass border-radius-all q-mt-md" flat>
        <q-card-section class="text-subtitle1 text-weight-bold">
          {{ t('settings.updates.title') }}
        </q-card-section>
        <q-card-section class="q-pt-none column q-gutter-sm">
          <div class="field-caption">{{ t('settings.updates.version') }}: {{ appVersion }}</div>
          <div v-if="updateStatus" class="field-caption">{{ updateStatus }}</div>
          <q-btn
            :label="t('settings.updates.check')"
            icon="refresh"
            no-caps
            unelevated
            color="primary"
            data-update-action="check"
            :loading="updating"
            :disable="updating || installRunning"
            @click="checkForUpdates"
          />
          <div v-if="installRunning" class="column q-gutter-xs">
            <q-linear-progress
              :indeterminate="updateTotalBytes === 0"
              :value="updateTotalBytes === 0 ? undefined : updateDownloadedBytes / updateTotalBytes"
              color="primary"
              rounded
            />
          </div>
        </q-card-section>
      </q-card>

      <!-- Bestätigung vor der Installation -->
      <q-dialog v-model="updateDialogOpen" persistent>
        <q-card class="glass border-radius-all">
          <q-card-section class="text-subtitle1 text-weight-bold">
            {{ t('settings.updates.availableTitle') }}
          </q-card-section>
          <q-card-section class="column q-gutter-xs q-pt-none">
            <div>{{ t('settings.updates.available', { version: availableUpdate?.version }) }}</div>
            <template v-if="availableUpdate?.body">
              <div class="text-weight-bold q-mt-sm">{{ t('settings.updates.notes') }}</div>
              <div class="update-notes">{{ availableUpdate.body }}</div>
            </template>
            <div class="field-caption q-mt-sm">{{ t('settings.updates.restartHint') }}</div>
          </q-card-section>
          <q-card-actions align="right">
            <q-btn
              flat
              no-caps
              :label="t('settings.updates.later')"
              data-update-action="later"
              :disable="installRunning"
              @click="deferUpdate"
            />
            <q-btn
              unelevated
              no-caps
              color="primary"
              :label="t('settings.updates.install')"
              data-update-action="install"
              :loading="installRunning"
              :disable="installRunning"
              @click="startInstall"
            />
          </q-card-actions>
        </q-card>
      </q-dialog>
    </template>

    <!-- Updates hint: every platform without the in-app updater (Linux/macOS,
         Android, iOS). No download or install here — only a link to the
         release page. -->
    <q-card v-else-if="hintSupported" class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.updates.title') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <div class="field-caption">{{ t('settings.updates.version') }}: {{ appVersion }}</div>
        <div v-if="hintStatus" class="field-caption">{{ hintStatus }}</div>
        <template v-if="availableHint?.notes">
          <div class="text-weight-bold">{{ t('settings.updates.notes') }}</div>
          <div class="update-notes">{{ availableHint.notes }}</div>
        </template>
        <q-btn
          :label="t('settings.updates.check')"
          icon="refresh"
          no-caps
          unelevated
          color="primary"
          data-update-action="check-hint"
          :loading="hintUpdating"
          :disable="hintUpdating"
          @click="checkForUpdateHint"
        />
        <q-btn
          :label="t('settings.updates.openDownload')"
          icon="download"
          no-caps
          unelevated
          color="primary"
          data-update-action="download"
          @click="openDownloadPage"
        />
      </q-card-section>
    </q-card>

    <PairedDevicesSection />

    <!-- Backup & Wiederherstellung -->
    <q-card class="glass border-radius-all q-mt-md" flat>
      <q-card-section class="text-subtitle1 text-weight-bold">
        {{ t('settings.backup') }}
      </q-card-section>
      <q-card-section class="q-pt-none column q-gutter-sm">
        <div class="field-caption">
          {{ desktop ? t('settings.backupHintDesktop') : t('settings.backupHint') }}
        </div>
        <q-btn
          :label="t('settings.backupCreate')"
          icon="backup"
          no-caps
          unelevated
          color="primary"
          :loading="backupRunning"
          :disable="backupRunning || restoreRunning"
          @click="createBackup"
        />
        <div v-if="backupRunning" class="column q-gutter-xs">
          <div class="field-caption">{{ backupPhaseLabel }}</div>
          <q-linear-progress
            :indeterminate="backupTotalBytes === 0"
            :value="backupTotalBytes === 0 ? undefined : backupCurrentBytes / backupTotalBytes"
            color="primary"
            rounded
          />
        </div>

        <q-separator class="q-my-sm" />

        <div class="field-caption">
          {{ desktop ? t('settings.restoreHintDesktop') : t('settings.restoreHint') }}
        </div>
        <q-btn
          :label="t('settings.restore')"
          icon="restore"
          no-caps
          unelevated
          color="primary"
          data-restore-action="pick"
          :loading="restoreRunning"
          :disable="restoreRunning || backupRunning"
          @click="pickRestoreFile"
        />
        <div v-if="restoreRunning" class="column q-gutter-xs">
          <div class="field-caption">{{ restorePhaseLabel }}</div>
          <q-linear-progress
            :indeterminate="restoreTotalBytes === 0"
            :value="restoreTotalBytes === 0 ? undefined : restoreCurrentBytes / restoreTotalBytes"
            color="primary"
            rounded
          />
        </div>
        <q-file
          v-if="!desktop"
          ref="restoreFile"
          v-model="restoreFileModel"
          class="hidden-file-input"
          accept=".tar.xz,application/x-xz"
          @update:model-value="onRestoreFilePicked"
        />
      </q-card-section>
    </q-card>

    <!-- Wiederherstellen bestätigen -->
    <q-dialog v-model="restoreDialogOpen" persistent>
      <q-card class="glass border-radius-all">
        <q-card-section class="text-subtitle1 text-weight-bold">
          {{ t('settings.restoreDialogTitle') }}
        </q-card-section>
        <q-card-section class="column q-gutter-xs q-pt-none">
          <template v-if="restorePreview">
            <div>
              {{ t('settings.restoreDialogDate') }}:
              {{ formatBackupDate(restorePreview.createdAt * 1000) }}
            </div>
            <div>{{ t('settings.restoreDialogVersion') }}: {{ restorePreview.appVersion }}</div>
            <div>{{ t('settings.restoreDialogFormat') }}: {{ restorePreview.formatVersion }}</div>
            <div>
              {{ t('settings.restoreDialogPatterns') }}: {{ restorePreview.counts.patterns }}
            </div>
            <div>{{ t('settings.restoreDialogFabrics') }}: {{ restorePreview.counts.fabrics }}</div>
            <div>
              {{ t('settings.restoreDialogProjects') }}: {{ restorePreview.counts.projects }}
            </div>
            <div>{{ t('settings.restoreDialogFiles') }}: {{ restorePreview.counts.files }}</div>
            <div>
              {{ t('settings.restoreDialogKnowledge') }}: {{ restorePreview.counts.knowledge ?? 0 }}
            </div>
          </template>
          <div class="text-negative text-weight-bold">{{ t('settings.restoreWarning') }}</div>
        </q-card-section>
        <q-card-actions align="between">
          <q-btn
            flat
            no-caps
            :label="t('settings.restoreBeforeBackup')"
            :disable="restoreRunning || backupRunning"
            @click="createBackup"
          />
          <div>
            <q-btn
              flat
              no-caps
              :label="t('settings.restoreCancel')"
              data-restore-action="cancel"
              :disable="restoreRunning || backupRunning"
              @click="cancelRestore"
            />
            <q-btn
              unelevated
              no-caps
              color="primary"
              :label="t('settings.restoreConfirm')"
              data-restore-action="confirm"
              :loading="restoreRunning"
              :disable="restoreRunning || backupRunning"
              @click="confirmRestore"
            />
          </div>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
/**
 * Settings page: theme, language, units (length/width), currency and photo quality.
 * Changes apply immediately and are persisted via `@tauri-apps/plugin-store`.
 */
import { computed, onUnmounted, ref, shallowRef } from 'vue';
import { Notify, useQuasar } from 'quasar';
import { useI18n } from 'vue-i18n';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { ThemeMode } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';
import { applySystemBarIcons } from 'src/utils/systemBars';
import { applyOrientation, supportsOrientation } from 'src/utils/orientation';
import {
  commitRestore,
  discardStagedBackup,
  exportBackup,
  pickRestoreBackup,
  shareFile,
  stageBackupFile,
} from 'src/utils';
import type { RestorePreview } from 'src/utils';
import { isNativeDesktop } from 'src/utils/nativeDesktop';
import PairedDevicesSection from 'src/components/sync/PairedDevicesSection.vue';
import { getVersion } from '@tauri-apps/api/app';
import { openUrl } from '@tauri-apps/plugin-opener';
import { isTauri } from '@tauri-apps/api/core';
import { checkForUpdate, installUpdate, isUpdaterSupported } from 'src/utils/updater';
import type { Update } from '@tauri-apps/plugin-updater';
import { checkUpdateHint, DOWNLOAD_URL } from 'src/api/update';
import type { UpdateHint } from 'src/api/update';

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

const orientationOptions = computed(() => [
  { label: t('settings.orientationAuto'), value: 'auto' },
  { label: t('settings.orientationPortrait'), value: 'portrait' },
  { label: t('settings.orientationLandscape'), value: 'landscape' },
]);

// Orientation can only be locked in the native mobile app; hide the selector elsewhere.
const showOrientation = supportsOrientation();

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

const onOrientationChange = () => {
  void applyOrientation(settings.orientation);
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
  if (backupRunning.value || restoreRunning.value) return;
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

    const result = await exportBackup();
    if (!result) return; // user cancelled the desktop save dialog: no toast
    if (result.share) {
      await shareFile(result.path);
      Notify.create({ type: 'positive', message: t('settings.backupReady') });
    } else {
      Notify.create({
        type: 'positive',
        message: t('settings.backupSaved', { path: result.path }),
      });
    }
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

// ── Restore ─────────────────────────────────────────────────────────────────
type RestorePhase = 'extract' | 'validate' | 'migrate' | 'done';

// Desktop picks + prepares the backup natively; mobile stages a picked file.
const desktop = isNativeDesktop();

const restoreFile = ref<{ pickFiles: () => void } | null>(null);
const restoreFileModel = ref<File | null>(null);
const restoreRunning = ref(false);
const restorePhase = ref<RestorePhase>('extract');
const restoreCurrentBytes = ref(0);
const restoreTotalBytes = ref(0);
const restoreDialogOpen = ref(false);
const restorePreview = ref<RestorePreview | null>(null);
let unlistenRestore: (() => void) | null = null;
// The prepared job this page owns; cancelled when abandoned, unless confirming.
let ownedJobId: string | null = null;
let confirmInFlight = false;
let unmounted = false;

const restorePhaseLabel = computed(() => {
  const labels: Record<RestorePhase, string> = {
    extract: t('settings.restorePhaseExtract'),
    validate: t('settings.restorePhaseValidate'),
    migrate: t('settings.restorePhaseMigrate'),
    done: t('settings.backupPhaseArchive'),
  };
  return labels[restorePhase.value];
});

const formatBackupDate = (ms: number): string =>
  new Date(ms).toLocaleString(locale.value === 'de' ? 'de-DE' : 'en-US');

/** Invoke `cancel_restore` for a job id. */
const cancelRestoreJob = async (jobId: string): Promise<void> => {
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke('cancel_restore', { jobId });
};

/** Best-effort release of the owned job (never while a confirm is in flight). */
const releaseOwnedJob = () => {
  const jobId = ownedJobId;
  if (!jobId || confirmInFlight) return;
  ownedJobId = null;
  void cancelRestoreJob(jobId).catch((e) => {
    console.warn('releaseOwnedJob: could not cancel the staged restore', e);
  });
};

/** Listen for `restore-progress` and mirror it into the shared progress UI. */
const listenRestoreProgress = async () => {
  const { listen } = await import('@tauri-apps/api/event');
  return listen<{
    phase: RestorePhase;
    currentBytes: number;
    totalBytes: number;
  }>('restore-progress', ({ payload }) => {
    restorePhase.value = payload.phase;
    restoreCurrentBytes.value = payload.currentBytes;
    restoreTotalBytes.value = payload.totalBytes;
  });
};

/** Adopt a prepared job and show its preview; release it if the page is gone. */
const adoptPreparedJob = (jobId: string, preview: RestorePreview) => {
  ownedJobId = jobId;
  if (unmounted) {
    releaseOwnedJob();
    return;
  }
  restorePreview.value = preview;
  restoreDialogOpen.value = true;
};

/** Open the restore picker: native on desktop, the hidden file input on mobile. */
const pickRestoreFile = async () => {
  if (restoreRunning.value || restoreDialogOpen.value || backupRunning.value) return;
  if (desktop) {
    await pickDesktopBackup();
  } else {
    restoreFile.value?.pickFiles();
  }
};

const onRestoreFilePicked = async (file: File | null) => {
  if (!file || restoreRunning.value) return;
  await runImport(file);
};

/** Desktop: choose + prepare a backup natively. */
const pickDesktopBackup = async () => {
  restoreRunning.value = true;
  restorePhase.value = 'extract';
  restoreCurrentBytes.value = 0;
  restoreTotalBytes.value = 0;

  try {
    unlistenRestore = await listenRestoreProgress();
    const picked = await pickRestoreBackup();
    if (!picked) return; // picker dismissed: quiet, nothing prepared
    adoptPreparedJob(picked.jobId, picked.preview);
  } catch (e) {
    console.warn('pickDesktopBackup failed', e);
    if (!unmounted) {
      Notify.create({ type: 'negative', message: t('settings.restoreFailed') });
    }
  } finally {
    unlistenRestore?.();
    unlistenRestore = null;
    restoreRunning.value = false;
  }
};

/** Mobile: stage the picked file into the cache inbox, then prepare it. */
const runImport = async (file: File) => {
  restoreRunning.value = true;
  restorePhase.value = 'extract';
  restoreCurrentBytes.value = 0;
  restoreTotalBytes.value = 0;

  try {
    unlistenRestore = await listenRestoreProgress();

    const jobId = await stageBackupFile(file);
    if (unmounted) {
      // Staged but never prepared: drop the inbox file, no job to release.
      await discardStagedBackup(jobId);
      return;
    }
    adoptPreparedJob(jobId, await commitRestore(jobId));
  } catch (e) {
    console.warn('runImport failed', e);
    if (!unmounted) {
      Notify.create({ type: 'negative', message: t('settings.restoreFailed') });
    }
  } finally {
    unlistenRestore?.();
    unlistenRestore = null;
    restoreRunning.value = false;
  }
};

const cancelRestore = async () => {
  // Shared in-flight guard: never overlap a confirm/cancel.
  if (restoreRunning.value || confirmInFlight) return;
  const jobId = ownedJobId;
  if (!jobId) {
    restoreDialogOpen.value = false;
    restorePreview.value = null;
    return;
  }
  restoreRunning.value = true;
  try {
    await cancelRestoreJob(jobId);
    ownedJobId = null;
    restoreDialogOpen.value = false;
    restorePreview.value = null;
  } catch (e) {
    // Keep the pending id and dialog so the user can retry; never pretend success.
    console.warn('cancelRestore failed', e);
    Notify.create({ type: 'negative', message: t('settings.restoreCancelFailed') });
  } finally {
    restoreRunning.value = false;
  }
};

const confirmRestore = async () => {
  const jobId = ownedJobId;
  // Shared in-flight guard, and never race a running pre-restore backup.
  if (!jobId || restoreRunning.value || backupRunning.value) return;
  restoreRunning.value = true;
  confirmInFlight = true;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke<boolean>('confirm_restore', { jobId });
    // The data is already replaced in-process; reload so all stores and the
    // settings store re-read the restored data.
    ownedJobId = null;
    restoreDialogOpen.value = false;
    unlistenRestore?.();
    unlistenRestore = null;
    Notify.create({ type: 'positive', message: t('settings.restoreDone') });
    window.location.reload?.();
  } catch (e) {
    // Keep ownership + preview so the user can retry or cancel explicitly; the
    // backend journal may still be prepared and would otherwise block restores.
    console.warn('confirmRestore failed', e);
    Notify.create({ type: 'negative', message: t('settings.restoreFailed') });
  } finally {
    confirmInFlight = false;
    restoreRunning.value = false;
  }
};

// ── Updates (Windows desktop only) ───────────────────────────────────────────
const updaterSupported = isUpdaterSupported();
// Every other native build (Linux/macOS desktop, Android, iOS): plain hint only.
const hintSupported = !updaterSupported && isTauri();
const appVersion = ref('');
const updating = ref(false);
const installRunning = ref(false);
const updateDialogOpen = ref(false);
const availableUpdate = shallowRef<Update | null>(null);
const updateStatus = ref('');
const updateDownloadedBytes = ref(0);
const updateTotalBytes = ref(0);

// Hint state (non-Windows).
const hintUpdating = ref(false);
const hintStatus = ref('');
const availableHint = shallowRef<UpdateHint | null>(null);

if (updaterSupported || hintSupported) {
  void getVersion()
    .then((v) => (appVersion.value = v))
    .catch(() => {});
}

/** Check the manifest and offer a found update; report the outcome in the card. */
const checkForUpdates = async () => {
  if (updating.value || installRunning.value) return;
  updating.value = true;
  updateStatus.value = t('settings.updates.checking');
  try {
    const update = await checkForUpdate();
    if (!update) {
      updateStatus.value = t('settings.updates.upToDate');
      return;
    }
    availableUpdate.value = update;
    updateStatus.value = t('settings.updates.available', { version: update.version });
    updateDialogOpen.value = true;
  } catch (e) {
    console.warn('checkForUpdates failed', e);
    updateStatus.value = t('settings.updates.checkFailed');
  } finally {
    updating.value = false;
  }
};

/** Download and install the offered update; on Windows the installer restarts the app. */
const startInstall = async () => {
  const update = availableUpdate.value;
  if (!update || installRunning.value) return;
  installRunning.value = true;
  updateDownloadedBytes.value = 0;
  updateTotalBytes.value = 0;
  updateStatus.value = t('settings.updates.downloading');
  try {
    await installUpdate(update, (progress) => {
      updateDownloadedBytes.value = progress.downloaded;
      updateTotalBytes.value = progress.total;
    });
    // Windows quits this process while the installer runs and restarts the app
    // afterwards (`/R`), so nothing after this point executes.
    updateStatus.value = t('settings.updates.installing');
  } catch (e) {
    console.warn('installUpdate failed', e);
    updateStatus.value = t('settings.updates.installFailed');
    Notify.create({ type: 'negative', message: t('settings.updates.installFailed') });
  } finally {
    installRunning.value = false;
  }
};

const deferUpdate = () => {
  if (installRunning.value) return;
  updateDialogOpen.value = false;
};

/** Non-Windows: check the manifest and show the available version (no install). */
const checkForUpdateHint = async () => {
  if (hintUpdating.value) return;
  hintUpdating.value = true;
  hintStatus.value = t('settings.updates.checking');
  try {
    const hint = await checkUpdateHint();
    availableHint.value = hint;
    hintStatus.value = hint
      ? t('settings.updates.available', { version: hint.version })
      : t('settings.updates.upToDate');
  } catch (e) {
    console.warn('checkForUpdateHint failed', e);
    hintStatus.value = t('settings.updates.checkFailed');
  } finally {
    hintUpdating.value = false;
  }
};

/** Open the fixed release page in the system browser. */
const openDownloadPage = async () => {
  try {
    await openUrl(DOWNLOAD_URL);
  } catch (e) {
    console.warn('openDownloadPage failed', e);
  }
};

onUnmounted(() => {
  unmounted = true;
  unlistenRestore?.();
  unlistenRestore = null;
  releaseOwnedJob();
});
</script>

<style lang="scss" scoped>
.page-title {
  font-size: 1.6rem;
  font-weight: 700;
  color: var(--it-text);
}
.hidden-file-input {
  display: none;
}
.update-notes {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  max-height: 40vh;
  overflow-y: auto;
}
</style>
