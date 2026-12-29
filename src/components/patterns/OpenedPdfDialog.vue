<!--
OpenedPdfDialog.vue - choice dialog for PDFs received from the OS.

Shown globally (in MainLayout) whenever a handoff is waiting. The user chooses
whether the files belong to a pattern or a knowledge entry.
-->
<template>
  <q-dialog :model-value="visible" :persistent="attaching" @update:model-value="onDialogUpdate">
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
        <q-option-group v-model="target" :options="targets" inline :disable="attaching" />
        <q-select
          v-model="selectedId"
          :options="options"
          :label="t(target === 'pattern' ? 'openedPdf.selectLabel' : 'knowledge.handoffSelect')"
          emit-value
          map-options
          :loading="loadingTargets"
          :disable="!options.length || attaching"
        />
        <div v-if="!options.length && !loadingTargets" class="text-caption text-muted q-mt-xs">
          {{
            target === 'knowledge' && knowledgeStoreLoadFailed
              ? t('knowledge.loadFailed')
              : t(target === 'pattern' ? 'openedPdf.noPatterns' : 'knowledge.handoffEmpty')
          }}
        </div>
      </q-card-section>

      <q-card-actions class="column q-gutter-y-xs full-width q-pa-md">
        <q-btn
          class="glass-btn glass-bg-primary glass-text border-radius-all full-width"
          :label="t(target === 'pattern' ? 'patterns.new' : 'knowledge.new')"
          :disable="attaching"
          @click="newTarget"
        />
        <q-btn
          class="glass-btn glass-text border-radius-all full-width"
          :label="t(target === 'pattern' ? 'openedPdf.addToPattern' : 'knowledge.handoffAdd')"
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
  <KnowledgeEditor
    v-if="knowledgeDraft"
    :entry="knowledgeDraft"
    :initial-files="knowledgeFiles"
    @attached="consumeOpenedFiles"
    @cancel="closeKnowledgeDraft"
    @saved="onKnowledgeSaved"
  />
</template>

<script setup lang="ts">
/**
 * @file OpenedPdfDialog.vue
 *
 * Domain stores are touched lazily (only while the dialog is shown), so mounting
 * this globally never requires an active Pinia instance.
 */
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { useQuasar } from 'quasar';
import { error } from '@tauri-apps/plugin-log';
import { usePatternStore } from 'src/stores/patternStore';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import { useFolderStore } from 'src/stores/folderStore';
import {
  clearOpenedFiles,
  consumeOpenedFiles,
  useOpenedFilesStore,
} from 'src/stores/openedFilesStore';
import type { Knowledge, NewKnowledgeFile } from 'src/types/extendedKnowledge';
import type { Folder } from 'src/types/folder';
import KnowledgeEditor from 'src/components/knowledge/KnowledgeEditor.vue';
import {
  emptyKnowledge,
  knowledgeFileName,
  knowledgeNotesText,
  stageKnowledgePdf,
} from 'src/components/knowledge/knowledgeDraft';
import { folderTrail } from 'src/components/folders/folderTrail';
import { attachPdfsToPattern } from 'src/utils';
import { formatSizes } from './sizes';

const { t } = useI18n();
const $q = useQuasar();
const router = useRouter();
const openedFiles = useOpenedFilesStore();

/** Whether the choice is currently blocking a handoff. */
const visible = computed(
  () => openedFiles.pending.length > 0 && !openedFiles.handoff && !knowledgeDraft.value,
);
/** Received-but-unassigned staged paths. */
const pending = computed(() => openedFiles.pending);

const selectedId = ref<string | null>(null);
const attaching = ref(false);
const target = ref<'pattern' | 'knowledge'>('pattern');
const targets = computed(() => [
  { value: 'pattern', label: t('nav.patterns') },
  { value: 'knowledge', label: t('nav.knowledge') },
]);
const options = ref<Array<{ label: string; value: string }>>([]);
const loadingTargets = ref(false);
const knowledgeDraft = ref<Knowledge | null>(null);
const knowledgeFiles = ref<NewKnowledgeFile[]>([]);
const knowledgeStoreLoadFailed = ref(false);

/** Filename for display (never the full path). */
const baseName = (path: string): string => path.split('/').pop() || path;

function knowledgeOptions(entries: Knowledge[], folders: Folder[]) {
  const options = entries.map((entry) => {
    const path = folderTrail(folders, entry.folderId)
      .map((folder) => folder.name)
      .join(' › ');
    const label = `${entry.name} · ${path || t(entry.folderId ? 'knowledge.handoffUnknownFolder' : 'folders.noFolder')}`;
    return { label, entry };
  });
  const groupSizes = (labels: string[]) => {
    const sizes = new Map<string, number>();
    for (const label of labels) sizes.set(label, (sizes.get(label) ?? 0) + 1);
    return sizes;
  };
  const duplicates = groupSizes(options.map(({ label }) => label));
  const withContext = options.map(({ label, entry }) => {
    if (duplicates.get(label) === 1) return { label, value: entry.id };
    const notes = knowledgeNotesText(entry.notes).replace(/\s+/g, ' ');
    const snippet = notes.length > 48 ? `${notes.slice(0, 48)}…` : notes;
    const file = entry.files[0];
    return {
      label: [label, file && knowledgeFileName(file), snippet].filter(Boolean).join(' · '),
      value: entry.id,
    };
  });
  const indistinguishable = groupSizes(withContext.map(({ label }) => label));
  return withContext.map((option) =>
    indistinguishable.get(option.label) === 1
      ? option
      : { ...option, label: `${option.label} · ${option.value.slice(-8)}` },
  );
}

watch(
  [visible, target],
  async ([isVisible, domain], _, onCleanup) => {
    selectedId.value = null;
    options.value = [];
    if (!isVisible) return;
    let active = true;
    onCleanup(() => {
      active = false;
    });
    loadingTargets.value = true;
    try {
      if (domain === 'knowledge') {
        const store = useKnowledgeStore();
        const folders = useFolderStore();
        await Promise.all([
          store.loadKnowledge(true),
          folders.loadFolders('knowledge', true).catch(() => undefined),
        ]);
        if (!active) return;
        knowledgeStoreLoadFailed.value = store.loadFailed;
        options.value = knowledgeOptions(store.entries, folders.folders.knowledge ?? []);
      } else {
        const store = usePatternStore();
        await store.loadPatterns(true);
        if (!active) return;
        options.value = store.patterns.map((p) => {
          const name = p.name || t('patterns.unnamed', { id: p.id });
          const size = formatSizes(p.sizes ?? []);
          return { label: size ? `${name} · ${size}` : name, value: p.id };
        });
      }
    } finally {
      if (active) loadingTargets.value = false;
    }
  },
  { immediate: true },
);

const prepareKnowledgeFiles = async (files: typeof openedFiles.pending) => {
  const staged: NewKnowledgeFile[] = [];
  for (const file of files) staged.push(await stageKnowledgePdf(file));
  return staged;
};

const newTarget = async () => {
  if (attaching.value) return;
  attaching.value = true;
  try {
    if (target.value === 'pattern') {
      if (router.currentRoute.value.name !== 'patterns') {
        const failure = await router.push({ name: 'patterns' });
        if (failure || router.currentRoute.value.name !== 'patterns') return;
      }
      openedFiles.handoff = true;
      return;
    }
    knowledgeFiles.value = await prepareKnowledgeFiles([...openedFiles.pending]);
    knowledgeDraft.value = emptyKnowledge(null);
  } catch {
    $q.notify({ type: 'negative', message: t('openedPdf.failed') });
  } finally {
    attaching.value = false;
  }
};

const closeKnowledgeDraft = () => {
  knowledgeDraft.value = null;
  knowledgeFiles.value = [];
};

const onKnowledgeSaved = () => {
  closeKnowledgeDraft();
  void router.push({ name: 'knowledge' });
};

const attach = async () => {
  if (selectedId.value == null || attaching.value) return;
  const id = selectedId.value;
  const queued = [...openedFiles.pending];
  attaching.value = true;
  try {
    if (target.value === 'knowledge') {
      const store = useKnowledgeStore();
      const newFiles = await prepareKnowledgeFiles(queued);
      await store.attachKnowledgeFiles(id, newFiles);
    } else {
      await attachPdfsToPattern(id, queued);
      await usePatternStore().loadPatterns(true);
    }
    $q.notify({ type: 'positive', message: t('openedPdf.success') });
    consumeOpenedFiles(queued.map((file) => file.path));
  } catch (e) {
    await error(`PDF handoff to ${target.value} failed: ${String(e)}`);
    $q.notify({ type: 'negative', message: t('openedPdf.failed') });
  } finally {
    attaching.value = false;
  }
};

/** Discard the received files (staged orphans are removed by the startup cleanup). */
const cancel = () => clearOpenedFiles();

/** Backdrop / ESC close = cancel. */
const onDialogUpdate = (value: boolean) => {
  if (!value && !attaching.value && visible.value) cancel();
};
</script>

<style scoped>
.text-muted {
  color: var(--it-text-muted);
}
</style>
