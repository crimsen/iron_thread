<template>
  <q-card class="glass q-ma-sm border-radius-all" v-ripple @click="openProject">
    <q-card-section horizontal>
      <div class="col-auto">
        <q-img
          class="thumpnail border-radius-left"
          :src="mainImage"
        />
      </div>

      <div class="col">
        <div class="row full-width justify-center">
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.name" label="Name" />
          </div>
          <div class="col-6 q-px-sm q-py-xs">
            <q-input readonly :modelValue="project.size" label="Size" />
          </div>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.totalCosts != null">
          <q-input readonly :modelValue="`${project.totalCosts.toFixed(2)} \u20AC`" label="Total Costs" />
        </div>
        <div class="row q-px-sm q-py-xs" v-if="project.patterns?.length > 0">
          <q-chip size="sm" color="secondary" text-color="white">{{ project.patterns.length }} Pattern(s)</q-chip>
        </div>
        <div class="row q-px-sm q-py-xs" v-if="(project.fotoPaths?.length ?? 0) > 1">
          <q-chip size="sm" color="accent" text-color="white">{{ project.fotoPaths.length }} Foto(s)</q-chip>
        </div>
      </div>
    </q-card-section>
  </q-card>
  <q-dialog v-model="showDialog" v-if="modifyProject">
    <GenericInputs
      v-model="modifyProject"
      :schema="schema"
      @save="save"
      @cancel="cancel"
      @delete="deleteProject"
      deletable
    />
  </q-dialog>
</template>

<script setup lang="ts">
import type { Project } from 'src/types/extendenProject';
import { computed, ref } from 'vue';
import { convertFileSrc } from '@tauri-apps/api/core';
import GenericInputs from '../generic/GenericInputs.vue';
import { schema, emitCancel, emitSave } from './models';
import { toBase64 } from 'src/utils';
import { info } from '@tauri-apps/plugin-log';

const props = defineProps<{ project: Project }>();

const showDialog = ref(false);
const modifyProject = ref<Project>();

const openProject = () => {
  modifyProject.value = props.project;
  showDialog.value = true;
};

const mainImage = computed(() => {
  const paths = props.project.fotoPaths;
  if (paths && paths.length > 0 && paths[0]) {
    return convertFileSrc(paths[0]);
  }
  return '/upload_fabric.png';
});

const save = async (project: Project, file: File | undefined = undefined) => {
  if (file) {
    const full_base64 = await toBase64(file);
    project.fileData = full_base64.split(',')[1] as string;
  }
  await emitSave(project, file, showDialog);
  await info('click save');
};
const cancel = () => {
  emitCancel(modifyProject, showDialog);
};
const deleteProject = async (project: Project) => {
  await info('click delete');
};
</script>
<style lang="scss" scoped></style>
