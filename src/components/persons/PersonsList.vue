<template>
  <div ref="root" class="persons-list" @keydown="onKey">
    <LoadingOverlay
      :loading="store.isLoading && store.persons.length === 0"
      :label="t('persons.loading')"
      :absolute="true"
    />
    <div
      v-if="store.persons.length === 0 && !store.isLoading"
      class="empty-state text-center q-pa-xl"
    >
      <q-icon name="person" size="3rem" />
      <div class="empty-title q-mt-md">{{ t('persons.empty') }}</div>
      <div class="text-muted q-mt-xs">{{ t('persons.emptyHint') }}</div>
    </div>
    <div v-else class="row q-col-gutter-sm q-pa-sm">
      <div
        v-for="person in store.persons"
        :key="person.id"
        :class="splitView ? 'col-12 col-lg-6' : 'col-12 col-sm-6 col-md-4 col-lg-3'"
      >
        <PersonCard
          :person="person"
          :selected="person.id === selectedId"
          @activate="$emit('activate', $event)"
        />
      </div>
    </div>
  </div>
</template>
<script setup lang="ts">
import { onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePersonStore } from 'src/stores/personStore';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import PersonCard from './PersonCard.vue';
import { moveCardFocus } from 'src/utils/shortcuts';
const props = defineProps<{ selectedId?: string | null; splitView?: boolean }>();
defineEmits<{ activate: [id: string] }>();
const { t } = useI18n();
const store = usePersonStore();
const root = ref<HTMLElement | null>(null);
const onKey = (e: KeyboardEvent) => moveCardFocus(e, root.value);
onBeforeMount(() => store.loadPersons());
</script>
<style scoped>
.persons-list {
  position: relative;
  min-height: 200px;
}
</style>
