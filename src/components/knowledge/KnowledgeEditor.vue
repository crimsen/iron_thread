<template>
  <q-dialog :model-value="true" persistent class="entity-form-dialog">
    <q-card class="glass border-radius-all knowledge-form">
      <q-card-section>
        <h2 class="text-h6 q-ma-none">{{ t(entry.id ? 'knowledge.edit' : 'knowledge.new') }}</h2>
      </q-card-section>

      <q-form novalidate @submit="save">
        <q-card-section class="column q-gutter-y-md q-pt-none">
          <div v-if="showGrouping" class="column">
            <div class="text-subtitle2">{{ t('knowledge.grouping') }}</div>
            <q-option-group
              v-model="grouping"
              :options="groupingOptions"
              :disable="busy || partial"
            />
            <div v-if="grouping === 'separate' && notes" class="text-caption text-muted">
              {{ t('knowledge.groupSeparateNotes') }}
            </div>
          </div>

          <template v-if="grouping !== 'separate'">
            <q-input
              v-model="name"
              outlined
              autofocus
              :label="t('knowledge.name')"
              :readonly="busy"
              :error="submitted && !name.trim()"
              :error-message="t('knowledge.nameRequired')"
              hide-bottom-space
            />
            <fieldset class="knowledge-notes q-ma-none q-pa-none">
              <legend class="text-subtitle2">{{ t('fields.notes') }}</legend>
              <NotesEditor v-model="notes" :readonly="busy" />
            </fieldset>
          </template>

          <div class="column q-gutter-y-sm">
            <div class="text-subtitle2">{{ t('knowledge.attachments') }}</div>
            <div
              v-for="file in visibleFiles"
              :key="file.path"
              class="glass border-radius-all q-pa-sm"
            >
              <div class="row items-center no-wrap q-gutter-x-sm">
                <q-icon
                  :name="isKnowledgePdf(file.path) ? 'picture_as_pdf' : 'image'"
                  aria-hidden="true"
                />
                <q-input
                  v-model="file.displayName"
                  class="col"
                  dense
                  outlined
                  :readonly="busy"
                  :label="t('knowledge.fileName')"
                  :placeholder="initialNames[file.path]"
                />
                <q-btn
                  flat
                  round
                  icon="close"
                  :aria-label="
                    t('knowledge.removeFile', { name: file.displayName || initialNames[file.path] })
                  "
                  :disable="busy"
                  @click="removeFile(file.path)"
                />
              </div>
              <q-input
                v-if="grouping === 'separate'"
                v-model="batchNames[file.path]"
                outlined
                dense
                class="q-mt-sm"
                :label="t('knowledge.name')"
                :readonly="busy"
                :error="submitted && !batchNames[file.path]?.trim()"
                :error-message="t('knowledge.nameRequired')"
                hide-bottom-space
              />
            </div>
            <q-file
              v-model="picked"
              outlined
              multiple
              :accept="acceptedFiles"
              :label="t('knowledge.addFiles')"
              :disable="busy || partial"
              @update:model-value="addFiles"
              @rejected="rejectFiles"
            >
              <template #prepend><q-icon name="attach_file" /></template>
            </q-file>
            <div class="text-caption text-muted">{{ t('knowledge.fileTypes') }}</div>
            <q-expansion-item
              v-if="!partial"
              icon="link"
              :label="t('patterns.importUrlLabel')"
              :disable="busy"
            >
              <q-input
                v-model="pdfUrl"
                outlined
                type="url"
                :label="t('patterns.importUrlPlaceholder')"
                :readonly="busy"
                @keydown.enter.prevent="importPdf"
              />
              <q-btn
                class="glass-btn glass-text border-radius-all q-mt-sm"
                :disable="busy || !pdfUrl.trim()"
                :label="t('patterns.importUrlButton')"
                @click="importPdf"
              />
            </q-expansion-item>
            <div v-if="processing" role="status" class="text-caption">
              {{ t('knowledge.preparing') }}
            </div>
            <div v-if="fileError" role="alert" class="text-negative">{{ fileError }}</div>
            <div v-if="rejectedNames.length" role="alert" class="text-negative">
              {{ t('knowledge.rejectedFiles', { names: rejectedNames.join(', ') }) }}
            </div>
          </div>

          <div v-if="partial" role="status">{{ t('knowledge.partialSaved') }}</div>
          <div v-if="saveError" role="alert" class="text-negative">
            {{ t(saveError) }}
          </div>
        </q-card-section>

        <q-card-actions align="right" class="q-px-md q-pb-md">
          <q-btn
            class="glass-btn glass-text border-radius-all"
            :disable="busy"
            :label="t('common.cancel')"
            @click="cancel"
          />
          <q-btn
            class="glass-btn glass-text glass-bg-primary border-radius-all"
            type="submit"
            :disable="busy || (grouping === 'separate' && !additions.length)"
            :loading="saving"
            :label="t('common.save')"
          />
        </q-card-actions>
      </q-form>
    </q-card>
  </q-dialog>

  <q-dialog v-model="confirmCancel" persistent :aria-labelledby="discardLabelId">
    <q-card class="glass border-radius-all">
      <q-card-section :id="discardLabelId">{{ t('knowledge.discardPrompt') }}</q-card-section>
      <q-card-actions align="right">
        <q-btn
          class="glass-btn glass-text border-radius-all"
          :label="t('knowledge.keepEditing')"
          autofocus
          @click="finishDiscard(false)"
        />
        <q-btn
          class="glass-btn glass-text glass-bg-negative border-radius-all"
          :label="t('knowledge.discard')"
          @click="finishDiscard(true)"
        />
      </q-card-actions>
    </q-card>
  </q-dialog>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref, useId } from 'vue';
import { useI18n } from 'vue-i18n';
import NotesEditor from 'src/components/generic/NotesEditor.vue';
import type { Knowledge, NewKnowledgeFile } from 'src/types/extendedKnowledge';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import { importPdfFromUrl } from 'src/utils';
import {
  emptyKnowledge,
  isKnowledgePdf,
  knowledgeFileName,
  knowledgeWrite,
  stageKnowledgeFile,
  stageKnowledgePdf,
} from './knowledgeDraft';

const props = defineProps<{ entry: Knowledge; initialFiles?: NewKnowledgeFile[] }>();
const emit = defineEmits<{ saved: [id: string]; attached: [paths: string[]]; cancel: [] }>();
const { t } = useI18n();
const store = useKnowledgeStore();

const acceptedFiles = '.pdf,.jpg,.jpeg,.png';
const name = ref(props.entry.name);
const notes = ref(props.entry.notes);
const existing = ref(props.entry.files.map((file) => ({ ...file })));
const additions = ref<NewKnowledgeFile[]>([]);
const initialNames = reactive<Record<string, string>>({});
const batchNames = reactive<Record<string, string>>({});
const grouping = ref<'together' | 'separate'>('together');
const showGrouping = computed(
  () => !props.entry.id && (additions.value.length > 1 || partial.value),
);
const groupingOptions = computed(() => [
  { value: 'together', label: t('knowledge.groupTogether') },
  { value: 'separate', label: t('knowledge.groupSeparate') },
]);

const picked = ref<File[] | null>(null);
const pdfUrl = ref('');
const processing = ref(false);
const saving = ref(false);
const submitted = ref(false);
const fileError = ref('');
const rejectedNames = ref<string[]>([]);
let rejectedInSelection = false;
const saveError = ref<'knowledge.saveFailed' | 'knowledge.metadataConflict' | null>(null);
const partial = ref(false);
const confirmCancel = ref(false);
const discardLabelId = useId();
let leaveDecision: Promise<boolean> | undefined;
let resolveLeave: ((discard: boolean) => void) | undefined;
const busy = computed(() => processing.value || saving.value);
const visibleFiles = computed(() => [...existing.value, ...additions.value]);

function registerFile(file: NewKnowledgeFile) {
  initialNames[file.path] = knowledgeFileName(file);
  batchNames[file.path] =
    initialNames[file.path]!.replace(/\.[^.]+$/, '') || initialNames[file.path]!;
}
for (const file of existing.value) registerFile(file);
for (const file of props.initialFiles ?? []) {
  registerFile(file);
  additions.value.push({ ...file });
}
if (!name.value && additions.value.length === 1) name.value = batchNames[additions.value[0]!.path]!;

function rejectFiles(entries: { file: File }[]) {
  rejectedNames.value = entries.map(({ file }) => file.name);
  fileError.value = '';
  // QFile reports rejected files before emitting the accepted subset in the same event.
  rejectedInSelection = true;
  queueMicrotask(() => {
    rejectedInSelection = false;
  });
}

async function addFiles(files: File[] | null) {
  if (busy.value || !files?.length) return;
  processing.value = true;
  if (!rejectedInSelection) rejectedNames.value = [];
  fileError.value = '';
  try {
    for (const file of files) {
      try {
        addStagedFile(await stageKnowledgeFile(file));
      } catch {
        fileError.value = t('knowledge.fileFailed');
      }
    }
  } finally {
    picked.value = null;
    processing.value = false;
  }
}

function addStagedFile(file: NewKnowledgeFile) {
  registerFile(file);
  additions.value.push(file);
  if (!name.value && additions.value.length === 1) name.value = batchNames[file.path]!;
}

async function importPdf() {
  if (busy.value || !pdfUrl.value.trim()) return;
  processing.value = true;
  fileError.value = '';
  try {
    addStagedFile(await stageKnowledgePdf(await importPdfFromUrl(pdfUrl.value.trim())));
    pdfUrl.value = '';
  } catch {
    fileError.value = t('patterns.importError');
  } finally {
    processing.value = false;
  }
}

function removeFile(path: string) {
  if (busy.value) return;
  existing.value = existing.value.filter((file) => file.path !== path);
  additions.value = additions.value.filter((file) => file.path !== path);
  if (!showGrouping.value) grouping.value = 'together';
}

function withDisplayName(file: NewKnowledgeFile): NewKnowledgeFile {
  return { ...file, displayName: file.displayName?.trim() || initialNames[file.path] || null };
}

async function save() {
  if (busy.value) return;
  submitted.value = true;
  saveError.value = null;
  const separate = grouping.value === 'separate';
  if (
    separate
      ? !additions.value.length || additions.value.some((file) => !batchNames[file.path]?.trim())
      : !name.value.trim()
  )
    return;

  saving.value = true;
  try {
    if (separate) {
      let savedId = '';
      for (const file of additions.value) {
        const saved = await store.saveKnowledge(
          knowledgeWrite(
            emptyKnowledge(props.entry.folderId),
            batchNames[file.path]!,
            null,
            [],
            [withDisplayName(file)],
          ),
        );
        savedId = saved.id;
        emit('attached', [file.path]);
        // A retry only saves files not committed before a partial failure.
        additions.value = additions.value.filter((item) => item.path !== file.path);
        partial.value = additions.value.length > 0;
      }
      emit('saved', savedId);
    } else {
      const saved = await store.saveKnowledge(
        knowledgeWrite(
          props.entry,
          name.value,
          notes.value,
          existing.value,
          additions.value.map(withDisplayName),
        ),
      );
      emit(
        'attached',
        additions.value.map((file) => file.path),
      );
      emit('saved', saved.id);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : error;
    saveError.value =
      message === 'validation error: knowledge_metadata_conflict'
        ? 'knowledge.metadataConflict'
        : 'knowledge.saveFailed';
  } finally {
    saving.value = false;
  }
}

const dirty = computed(
  () =>
    name.value !== props.entry.name ||
    notes.value !== props.entry.notes ||
    !!pdfUrl.value.trim() ||
    partial.value ||
    additions.value.length > 0 ||
    existing.value.length !== props.entry.files.length ||
    existing.value.some(
      (file, index) => file.displayName !== props.entry.files[index]?.displayName,
    ),
);
function cancel() {
  if (dirty.value) confirmCancel.value = true;
  else emit('cancel');
}

function requestLeave(): boolean | Promise<boolean> {
  if (busy.value) return false;
  if (!dirty.value) return true;
  if (!leaveDecision) {
    leaveDecision = new Promise((resolve) => {
      resolveLeave = resolve;
    });
    confirmCancel.value = true;
  }
  return leaveDecision;
}

function finishDiscard(discard: boolean) {
  confirmCancel.value = false;
  if (resolveLeave) {
    resolveLeave(discard);
    resolveLeave = undefined;
    leaveDecision = undefined;
  } else if (discard) {
    emit('cancel');
  }
}

onBeforeUnmount(() => resolveLeave?.(false));
defineExpose({ requestLeave });
</script>

<style scoped>
.knowledge-form {
  width: min(100%, 38rem);
}
.knowledge-notes {
  border: 0;
  min-width: 0;
}
</style>
