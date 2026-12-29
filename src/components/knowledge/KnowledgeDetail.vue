<template>
  <q-card class="glass border-radius-all">
    <q-card-section class="row items-start no-wrap q-gutter-x-sm">
      <div class="col knowledge-title">
        <h2 class="text-h6 q-ma-none knowledge-title">{{ entry.name }}</h2>
        <FolderPath scope="knowledge" :folder-id="entry.folderId" :enabled="foldersEnabled" />
      </div>
      <q-btn flat round icon="close" :aria-label="t('common.close')" @click="emit('close')" />
    </q-card-section>

    <q-card-section v-if="entry.notes" class="q-pt-none">
      <NotesEditor :model-value="entry.notes" readonly />
    </q-card-section>

    <q-card-section class="q-pt-none">
      <h3 class="text-subtitle2 q-my-none">{{ t('knowledge.attachments') }}</h3>
      <p v-if="!entry.files.length" class="text-caption text-muted q-mb-none">
        {{ t('knowledge.noAttachments') }}
      </p>
      <q-list v-else separator class="q-mt-xs">
        <q-item v-for="file in entry.files" :key="file.id" class="q-px-none">
          <q-item-section>
            <q-btn
              flat
              no-caps
              align="left"
              class="knowledge-preview-btn glass-text border-radius-all"
              :aria-label="t('knowledge.previewNamed', { name: knowledgeFileName(file) })"
              @click="previewId = file.id"
            >
              <q-img
                v-if="file.previewPath"
                :src="convertFileSrc(file.previewPath)"
                class="knowledge-thumb border-radius-all q-mr-sm"
                loading="lazy"
                aria-hidden="true"
              >
                <template #error>
                  <q-icon :name="fileIcon(file)" />
                </template>
              </q-img>
              <q-icon v-else :name="fileIcon(file)" class="q-mr-sm" aria-hidden="true" />
              <span class="knowledge-title text-left">{{ knowledgeFileName(file) }}</span>
            </q-btn>
          </q-item-section>
          <q-item-section side>
            <q-btn
              flat
              round
              icon="more_vert"
              :aria-label="t('knowledge.fileActionsNamed', { name: knowledgeFileName(file) })"
            >
              <q-menu>
                <q-list>
                  <q-item clickable v-close-popup @click="openOriginal(file)">
                    <q-item-section>{{ originalActionLabel }}</q-item-section>
                  </q-item>
                  <q-item v-if="desktop" clickable v-close-popup @click="saveCopy(file)">
                    <q-item-section>{{ t('fileActions.saveCopy') }}</q-item-section>
                  </q-item>
                </q-list>
              </q-menu>
            </q-btn>
          </q-item-section>
        </q-item>
      </q-list>
      <div v-if="actionError" role="alert" class="text-negative">{{ actionError }}</div>
    </q-card-section>

    <q-card-actions align="right" class="q-px-md q-pb-md">
      <q-btn
        class="glass-btn glass-text border-radius-all"
        :label="t('common.delete')"
        :disable="deleting"
        @click="confirmDelete = true"
      />
      <q-btn
        class="glass-btn glass-text glass-bg-primary border-radius-all"
        :label="t('common.edit')"
        :disable="deleting"
        @click="emit('edit')"
      />
    </q-card-actions>
  </q-card>

  <q-dialog v-model="previewOpen">
    <q-card v-if="preview" class="glass border-radius-all knowledge-preview">
      <q-card-section class="row items-start no-wrap q-gutter-x-sm">
        <h2 class="text-subtitle1 q-ma-none col knowledge-title">
          {{ knowledgeFileName(preview) }}
        </h2>
        <q-btn flat round icon="close" :aria-label="t('common.close')" @click="previewId = null" />
      </q-card-section>
      <q-card-section class="q-pt-none">
        <div v-if="isKnowledgePdf(preview.path)" class="text-caption text-muted q-mb-sm">
          {{ t('knowledge.pdfFirstPage') }}
        </div>
        <q-img
          v-if="previewSource"
          :key="previewSource"
          :src="`${convertFileSrc(previewSource)}?preview=${previewRevision}`"
          :alt="knowledgeFileName(preview)"
          fit="contain"
          class="knowledge-preview-image border-radius-all"
        >
          <template #error>
            <div
              class="absolute-full flex flex-center text-center q-pa-md knowledge-preview-error"
              role="status"
            >
              {{ t('knowledge.previewUnavailable') }}
            </div>
          </template>
        </q-img>
        <p v-else class="q-ma-none">{{ t('knowledge.previewUnavailable') }}</p>
        <p
          v-if="originalUnavailable"
          class="text-caption text-muted q-mb-none q-mt-sm"
          role="status"
        >
          {{ t('knowledge.originalUnavailable') }}
        </p>
        <div v-if="actionError" role="alert" class="text-negative q-mt-sm">{{ actionError }}</div>
      </q-card-section>
      <q-card-actions align="right" class="q-px-md q-pb-md">
        <q-btn
          class="glass-btn glass-text glass-bg-primary border-radius-all"
          :label="originalActionLabel"
          :disable="originalUnavailable"
          @click="openPreview"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>

  <q-dialog v-model="confirmDelete" persistent>
    <q-card class="glass border-radius-all">
      <q-card-section>
        {{ t('knowledge.deleteConfirm', { name: entry.name }) }}
        <div v-if="deleteFailed" role="alert" class="text-negative q-mt-sm">
          {{ t('knowledge.deleteFailed') }}
        </div>
      </q-card-section>
      <q-card-actions align="right">
        <q-btn
          class="glass-btn glass-text border-radius-all"
          :label="t('common.cancel')"
          :disable="deleting"
          @click="confirmDelete = false"
        />
        <q-btn
          class="glass-btn glass-text glass-bg-negative border-radius-all"
          :label="t('common.delete')"
          :loading="deleting"
          @click="deleteEntry"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { Notify } from 'quasar';
import { useI18n } from 'vue-i18n';
import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { openPath } from '@tauri-apps/plugin-opener';
import { exists } from '@tauri-apps/plugin-fs';
import NotesEditor from 'src/components/generic/NotesEditor.vue';
import FolderPath from 'src/components/folders/FolderPath.vue';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import type { Knowledge, KnowledgeFile } from 'src/types/extendedKnowledge';
import { shareFile } from 'src/utils';
import { isNativeDesktop } from 'src/utils/nativeDesktop';
import { isKnowledgePdf, knowledgeFileName } from './knowledgeDraft';

const props = defineProps<{ entry: Knowledge; foldersEnabled: boolean }>();
const emit = defineEmits<{ close: []; edit: [] }>();
const { t } = useI18n();
const store = useKnowledgeStore();
const desktop = isNativeDesktop();
const originalActionLabel = computed(() => t(desktop ? 'fileActions.open' : 'knowledge.share'));

const previewId = ref<string | null>(null);
const preview = computed(() => props.entry.files.find((file) => file.id === previewId.value));
const previewOpen = computed({
  get: () => !!preview.value,
  set: (open) => {
    if (!open) previewId.value = null;
  },
});
const previewSource = computed(() => {
  const file = preview.value;
  if (!file) return null;
  return file.previewPath ?? (isKnowledgePdf(file.path) ? null : file.path);
});
const actionError = ref('');
const originalUnavailable = ref(false);
const previewRevision = ref(0);
const confirmDelete = ref(false);
const deleting = ref(false);
const deleteFailed = ref(false);

watch([preview, () => props.entry], async ([file], [previous], onCleanup) => {
  if (file?.id !== previous?.id || file?.path !== previous?.path) {
    actionError.value = '';
    originalUnavailable.value = false;
  }
  if (!file) {
    previewId.value = null;
    return;
  }
  // Media-only sync can change availability while keeping the same attachment path.
  previewRevision.value++;
  let active = true;
  onCleanup(() => {
    active = false;
  });
  const available = await exists(file.path).catch(() => undefined);
  if (active) originalUnavailable.value = available === false;
});
watch(confirmDelete, () => {
  deleteFailed.value = false;
});

function fileIcon(file: KnowledgeFile) {
  return isKnowledgePdf(file.path) ? 'picture_as_pdf' : 'image';
}

function openPreview() {
  if (preview.value) void openOriginal(preview.value);
}

async function openOriginal(file: KnowledgeFile) {
  actionError.value = '';
  try {
    if (desktop) await openPath(file.path);
    else await shareFile(file.path);
  } catch {
    actionError.value = t(desktop ? 'knowledge.openFailed' : 'knowledge.shareFailed');
  }
}

async function saveCopy(file: KnowledgeFile) {
  actionError.value = '';
  const name = knowledgeFileName(file);
  const extension = file.path.match(/\.[a-z]+$/i)?.[0];
  const suggestedName =
    extension && !name.toLowerCase().endsWith(extension.toLowerCase())
      ? `${name}${extension}`
      : name;
  try {
    const saved = await invoke<string | null>('save_media_copy', {
      source: file.path,
      suggestedName,
    });
    if (saved) Notify.create({ type: 'positive', message: t('fileActions.saved') });
  } catch {
    actionError.value = t('fileActions.saveFailed');
  }
}

async function deleteEntry() {
  if (deleting.value) return;
  deleting.value = true;
  deleteFailed.value = false;
  try {
    await store.deleteKnowledge(props.entry.id);
    confirmDelete.value = false;
    emit('close');
  } catch {
    deleteFailed.value = true;
  } finally {
    deleting.value = false;
  }
}
</script>

<style scoped>
.knowledge-title {
  min-width: 0;
  overflow-wrap: anywhere;
}
.knowledge-thumb {
  width: 2rem;
  height: 2rem;
  flex: none;
}
.knowledge-preview-btn {
  min-width: 0;
  padding-inline: 0;
}
.knowledge-preview-btn :deep(.q-btn__content) {
  justify-content: flex-start;
  flex-wrap: nowrap;
}
.knowledge-preview {
  width: min(100%, 40rem);
}
.knowledge-preview-image {
  height: min(58dvh, 30rem);
}
.knowledge-preview-error {
  color: var(--it-text);
  background: var(--it-surface-strong);
}
</style>
