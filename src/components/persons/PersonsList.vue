<template>
  <div ref="root" class="persons-list" @keydown="onKey">
    <LoadingOverlay
      :loading="store.isLoading && store.persons.length === 0"
      :label="t('persons.loading')"
      :absolute="true"
    />
    <div class="folder-list-content" :class="{ 'folders-enabled': settings.foldersEnabled }">
      <FolderNavigation
        v-if="settings.foldersEnabled"
        v-model="currentFolderId"
        scope="person"
        :enabled="true"
      />
      <ListToolbar
        v-model="search"
        :filters-enabled="settings.foldersEnabled"
        :active-filter-count="Number(settings.foldersEnabled && !currentFolderId && onlyUnfiled)"
      >
        <template #filters>
          <q-checkbox
            v-if="settings.foldersEnabled"
            v-model="onlyUnfiled"
            :disable="!!currentFolderId"
            :label="t('folders.onlyUnfiled')"
          />
        </template>
      </ListToolbar>
      <div
        v-if="settings.foldersEnabled && !currentFolderId && onlyUnfiled"
        class="row q-px-sm q-pb-sm"
      >
        <q-chip dense removable class="glass-bg-primary" @remove="onlyUnfiled = false">{{
          t('folders.onlyUnfiled')
        }}</q-chip>
      </div>
      <div
        v-if="store.persons.length === 0 && !store.isLoading"
        class="empty-state text-center q-pa-xl"
      >
        <q-icon name="person" size="3rem" />
        <div class="empty-title q-mt-md">{{ t('persons.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('persons.emptyHint') }}</div>
      </div>
      <div v-else-if="filteredPersons.length === 0" class="empty-state text-center q-pa-xl">
        <div class="text-muted">{{ t('list.noResults') }}</div>
      </div>
      <div v-else class="card-grid q-pa-sm">
        <div v-for="person in filteredPersons" :key="person.id">
          <PersonCard
            :person="person"
            :selected="person.id === selectedId"
            @activate="$emit('activate', $event)"
          />
        </div>
      </div>
    </div>
  </div>
</template>
<script setup lang="ts">
import { computed, onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { usePersonStore } from 'src/stores/personStore';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import PersonCard from './PersonCard.vue';
import ListToolbar from 'src/components/generic/ListToolbar.vue';
import FolderNavigation from 'src/components/folders/FolderNavigation.vue';
import { useSettingsStore } from 'src/stores/settingsStore';
import { moveCardFocus } from 'src/utils/shortcuts';
import { useListFilters } from 'src/composables/useListFilters';
const props = defineProps<{ selectedId?: string | null }>();
defineEmits<{ activate: [id: string] }>();
const { t } = useI18n();
const store = usePersonStore();
const settings = useSettingsStore();
const currentFolderId = ref<string | null>(null);
const { search, onlyUnfiled } = useListFilters('person');
const filteredPersons = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return store.persons.filter(
    (person) =>
      (!settings.foldersEnabled || (person.folderId ?? null) === currentFolderId.value) &&
      (!settings.foldersEnabled ||
        !!currentFolderId.value ||
        !onlyUnfiled.value ||
        (person.folderId ?? null) === null) &&
      [
        person.name,
        person.measurements?.height?.toString(),
        person.measurements?.bust?.toString(),
      ].some((value) => value?.toLocaleLowerCase().includes(query)),
  );
});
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
