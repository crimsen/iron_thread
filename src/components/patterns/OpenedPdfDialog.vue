<!--
OpenedPdfDialog.vue - choice dialog for PDFs received from the OS.

Shown globally (in MainLayout) whenever a handoff is waiting: lets the user add the
received PDF(s) to a new pattern or to an existing one, then clears the entry.
-->
<template>
  <q-dialog :model-value="visible" @update:model-value="onDialogUpdate">
    <q-card class="glass border-radius-all" style="min-width: 320px; max-width: 92vw">
      <q-card-section>
        <div class="text-subtitle1 text-weight-bold">{{ t('openedPdf.title') }}</div>
        <div class="text-caption text-muted q-mt-xs">{{ t('openedPdf.hint') }}</div>
      </q-card-section>

      <!-- Received files, shown by name (never the raw path) -->
      <q-card-section class="q-pt-none column q-gutter-y-xs">
        <div v-for="entry in pending" :key="entry.path" class="row items-center q-gutter-sm">
          <q-icon name="picture_as_pdf" color="red" />
          <div class="ellipsis">{{ entry.name || baseName(entry.path) }}</div>
        </div>
      </q-card-section>

      <q-card-section class="q-py-none">
        <q-select
          v-model="selectedId"
          :options="patternOptions"
          :label="t('openedPdf.selectLabel')"
          emit-value
          map-options
          :loading="loadingPatterns"
          :disable="!hasPatterns || attaching"
        />
        <div v-if="!hasPatterns && !loadingPatterns" class="text-caption text-muted q-mt-xs">
          {{ t('openedPdf.noPatterns') }}
        </div>
      </q-card-section>

      <q-card-actions class="column q-gutter-y-xs full-width q-pa-md">
        <q-btn
          class="glass-btn glass-bg-primary glass-text border-radius-all full-width"
          :label="t('patterns.new')"
          :disable="attaching"
          @click="newPattern"
        />
        <q-btn
          class="glass-btn glass-text border-radius-all full-width"
          :label="t('openedPdf.addToPattern')"
          :disable="selectedId == null || attaching"
          :loading="attaching"
          @click="attach"
        />
        <q-btn
          flat
          class="glass-text border-radius-all full-width"
          :label="t('common.cancel')"
          :disable="attaching"
          @click="cancel"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
/**
 * @file OpenedPdfDialog.vue
 *
 * Global choice dialog for PDFs the OS handed over. The paths live in the
 * {@link useOpenedFilesStore} singleton; this dialog only offers the two actions
 * ("new pattern" / "add to existing pattern") and clears the entry afterwards.
 *
 * The pattern store is touched lazily (only while the dialog is shown), so mounting
 * this globally never requires an active Pinia instance.
 */
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { useQuasar } from 'quasar';
import { error } from '@tauri-apps/plugin-log';
import { usePatternStore } from 'src/stores/patternStore';
import { clearOpenedFiles, useOpenedFilesStore } from 'src/stores/openedFilesStore';
import { attachPdfsToPattern } from 'src/utils';
import { formatSizes } from './sizes';

const { t } = useI18n();
const $q = useQuasar();
const router = useRouter();
const openedFiles = useOpenedFilesStore();

/** Whether the choice is currently blocking a handoff. */
const visible = computed(() => openedFiles.pending.length > 0 && !openedFiles.handoff);
/** Received-but-unassigned staged paths. */
const pending = computed(() => openedFiles.pending);

const selectedId = ref<string | null>(null);
const attaching = ref(false);
/** Existing patterns as `name · size` options (loaded while the dialog is open). */
const patternOptions = ref<Array<{ label: string; value: string }>>([]);
const loadingPatterns = ref(false);
const hasPatterns = ref(false);

/** Filename for display (never the full path). */
const baseName = (path: string): string => path.split('/').pop() || path;

// Load the patterns (and reset the selection) each time the dialog opens.
watch(
  visible,
  async (isVisible) => {
    selectedId.value = null;
    if (!isVisible) return;
    const patternStore = usePatternStore();
    loadingPatterns.value = true;
    try {
      await patternStore.loadPatterns(true);
      hasPatterns.value = patternStore.patterns.length > 0;
      patternOptions.value = patternStore.patterns.map((p) => {
        const name = p.name || t('patterns.unnamed', { id: p.id });
        const size = formatSizes(p.sizes ?? []);
        return { label: size ? `${name} · ${size}` : name, value: p.id };
      });
    } finally {
      loadingPatterns.value = false;
    }
  },
  { immediate: true },
);

/** Switch to the patterns page and let it open the add dialog with these PDFs. */
const newPattern = () => {
  openedFiles.handoff = true;
  void router.push({ name: 'patterns' });
};

/** Attach the received PDFs to the selected pattern, then clear the entry. */
const attach = async () => {
  if (selectedId.value == null) return;
  attaching.value = true;
  try {
    await attachPdfsToPattern(selectedId.value, [...openedFiles.pending]);
    await usePatternStore().loadPatterns(true);
    $q.notify({ type: 'positive', message: t('openedPdf.success') });
    clearOpenedFiles();
  } catch (e) {
    await error(`attachPdfsToPattern failed: ${String(e)}`);
    $q.notify({ type: 'negative', message: t('openedPdf.failed') });
  } finally {
    attaching.value = false;
  }
};

/** Discard the received files (staged orphans are removed by the startup cleanup). */
const cancel = () => clearOpenedFiles();

/** Backdrop / ESC close = cancel. */
const onDialogUpdate = (value: boolean) => {
  if (!value) cancel();
};
</script>

<style scoped>
.text-muted {
  color: var(--it-text-muted);
}
</style>
