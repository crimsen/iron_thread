<!--
PatternCard.vue - Card component for displaying a sewing pattern.

Shows pattern details and provides a dialog for editing.
Clicking the card opens an edit dialog with the pattern's form.
-->
<template>
  <q-card class="glass q-ma-sm border-radius-all" v-ripple @click="openPattern">
    <q-card-section horizontal>
      <div class="col-auto">
        <!-- PDF icon display -->
        <div
          class="thumpnail border-radius-left column items-center justify-center bg-grey-3"
          style="width: 100px; height: 100px"
        >
          <q-icon
            name="picture_as_pdf"
            size="40px"
            :color="pattern.filePaths && pattern.filePaths.length > 0 ? 'red' : 'grey-5'"
          />
          <div class="text-caption text-center text-grey" v-if="pattern.filePaths && pattern.filePaths.length > 0">
            {{ pattern.filePaths.length }} PDF(s)
          </div>
        </div>
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.name || 'Unnamed'" label="Name" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.designer" label="Designer" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.price" label="Price" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-chip v-if="pattern.projects && pattern.projects.length > 0" color="primary" text-color="white">
              {{ pattern.projects.length }} Project(s)
            </q-chip>
          </div>
        </div>
      </div>
    </q-card-section>
  </q-card>

  <q-dialog v-model="showDialog" v-if="modifyPattern">
    <GenericInputs
      v-model="modifyPattern"
      :schema="schema"
      @save="save"
      @cancel="cancel"
      @delete="deletePattern"
      deletable
    />
  </q-dialog>
</template>

<script setup lang="ts">
import type { Pattern } from 'src/types/extendedPattern';
import { ref } from 'vue';
import { debug } from '@tauri-apps/plugin-log';
import GenericInputs from '../generic/GenericInputs.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { toBase64 } from 'src/utils';

const props = defineProps<{ pattern: Pattern; readonly?: boolean }>();

const showDialog = ref(false);
const modifyPattern = ref<Pattern>();

/** Open the edit dialog for this pattern. */
const openPattern = () => {
  if (props.readonly) return;
  modifyPattern.value = props.pattern;
  showDialog.value = true;
};

/**
 * Save the pattern after optional file upload.
 * @param pattern - The modified pattern data
 * @param file - Optional File object for PDF upload
 */
const save = async (pattern: Pattern, file: File | undefined = undefined) => {
  if (file) {
    const fullBase64 = await toBase64(file);
    pattern.fileData = fullBase64.split(',')[1] as string;
  }
  await emitSave(pattern, showDialog);
};

/** Cancel editing and close the dialog. */
const cancel = () => {
  emitCancel(modifyPattern, showDialog);
};

/** Delete the pattern and close the dialog. */
const deletePattern = async (pattern: Pattern) => {
  await emitDelete(pattern, showDialog);
};
</script>
<style lang="scss" scoped></style>
