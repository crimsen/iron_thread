<template>
  <q-page class="column page-content">
    <div class="row no-wrap q-col-gutter-md">
      <div ref="list" class="col knowledge-list" @keydown="moveCardFocus($event, list)">
        <h1 class="text-h5 q-mt-none q-mb-md">{{ t('nav.knowledge') }}</h1>
        <div
          class="column folder-list-content"
          :class="{ 'folders-enabled': settings.foldersEnabled }"
        >
          <FolderNavigation
            v-if="settings.foldersEnabled"
            v-model="currentFolder"
            scope="knowledge"
            enabled
          />
          <ListToolbar v-model="search" />
          <div
            v-if="settings.foldersEnabled && search.trim()"
            class="text-caption text-muted q-px-sm q-pb-sm"
          >
            {{ t('knowledge.searchAll') }}
          </div>

          <div
            v-if="store.isLoading && !store.loaded && !store.entries.length"
            class="q-pa-md"
            role="status"
          >
            {{ t('common.loading') }}
          </div>
          <div v-if="store.loadFailed" class="q-pa-md" role="alert">
            <div>{{ t('knowledge.loadFailed') }}</div>
            <q-btn
              class="glass-btn glass-text border-radius-all q-mt-sm"
              :label="t('common.retry')"
              @click="store.loadKnowledge(true)"
            />
          </div>
          <div
            v-if="store.loaded && !visibleEntries.length && !store.loadFailed"
            class="text-center q-pa-lg"
          >
            <h2 class="text-subtitle1 q-my-none">{{ t(emptyTitle) }}</h2>
            <p v-if="!search.trim()" class="text-caption text-muted q-mb-none q-mt-xs">
              {{ t('knowledge.emptyHint') }}
            </p>
          </div>
          <q-list v-if="visibleEntries.length" separator class="glass border-radius-all">
            <q-item
              v-for="entry in visibleEntries"
              :key="entry.id"
              clickable
              data-focusable-card
              :class="{ 'knowledge-selected': selectedId === entry.id }"
              :aria-current="selectedId === entry.id ? 'true' : undefined"
              @click="selectedId = entry.id"
            >
              <q-item-section avatar>
                <q-icon :name="entry.files.length ? 'attach_file' : 'notes'" aria-hidden="true" />
              </q-item-section>
              <q-item-section class="knowledge-list-title">
                <q-item-label>{{ entry.name }}</q-item-label>
                <q-item-label v-if="entry.files.length" caption>
                  {{ t('knowledge.attachmentCount', entry.files.length) }}
                </q-item-label>
                <div v-if="settings.foldersEnabled">
                  <FolderPath scope="knowledge" :folder-id="entry.folderId" enabled />
                </div>
              </q-item-section>
              <q-item-section v-if="settings.foldersEnabled" side>
                <FolderMoveAction scope="knowledge" :id="entry.id" :name="entry.name" enabled />
              </q-item-section>
            </q-item>
          </q-list>
        </div>
      </div>

      <div v-if="selected && !mobile" class="col-auto">
        <div class="detail-panel">
          <KnowledgeDetail
            :key="selected.id"
            :entry="selected"
            :folders-enabled="settings.foldersEnabled"
            @close="selectedId = null"
            @edit="edit(selected)"
          />
        </div>
      </div>
    </div>

    <q-dialog v-if="selected && mobile" v-model="mobileDetailOpen" class="entity-form-dialog">
      <div class="knowledge-mobile-detail">
        <KnowledgeDetail
          :key="selected.id"
          :entry="selected"
          :folders-enabled="settings.foldersEnabled"
          @close="selectedId = null"
          @edit="edit(selected)"
        />
      </div>
    </q-dialog>

    <KnowledgeEditor
      v-if="draft"
      ref="editor"
      :entry="draft"
      @cancel="draft = null"
      @saved="onSaved"
    />

    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('knowledge.new')"
        @click="newEntry"
      >
        <q-tooltip>{{ t('shortcuts.new') }}</q-tooltip>
      </q-btn>
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onBeforeMount, ref, watch } from 'vue';
import { useQuasar } from 'quasar';
import { useI18n } from 'vue-i18n';
import { onBeforeRouteLeave } from 'vue-router';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
import FolderNavigation from 'src/components/folders/FolderNavigation.vue';
import FolderPath from 'src/components/folders/FolderPath.vue';
import ListToolbar from 'src/components/generic/ListToolbar.vue';
import KnowledgeDetail from 'src/components/knowledge/KnowledgeDetail.vue';
import KnowledgeEditor from 'src/components/knowledge/KnowledgeEditor.vue';
import { emptyKnowledge, matchesKnowledge } from 'src/components/knowledge/knowledgeDraft';
import { useKnowledgeStore } from 'src/stores/knowledgeStore';
import { useSettingsStore } from 'src/stores/settingsStore';
import type { Knowledge } from 'src/types/extendedKnowledge';
import { moveCardFocus, useGlobalShortcuts } from 'src/utils/shortcuts';

const { t } = useI18n();
const $q = useQuasar();
const store = useKnowledgeStore();
const settings = useSettingsStore();
const list = ref<HTMLElement | null>(null);
const search = ref('');
const currentFolder = ref<string | null>(null);
const selectedId = ref<string | null>(null);
const draft = ref<Knowledge | null>(null);
const editor = ref<InstanceType<typeof KnowledgeEditor> | null>(null);
const selected = computed(() => store.entries.find((entry) => entry.id === selectedId.value));
const mobile = computed(() => $q.screen.lt.md);
const mobileDetailOpen = computed({
  get: () => !!selected.value,
  set: (open) => {
    if (!open) selectedId.value = null;
  },
});
const visibleEntries = computed(() =>
  store.entries
    .filter((entry) =>
      matchesKnowledge(
        entry,
        search.value,
        settings.foldersEnabled ? (currentFolder.value ?? undefined) : undefined,
      ),
    )
    .sort((a, b) => a.name.localeCompare(b.name)),
);
const emptyTitle = computed(() => {
  if (search.value.trim()) return 'list.noResults';
  return settings.foldersEnabled && currentFolder.value
    ? 'knowledge.emptyFolder'
    : 'knowledge.empty';
});

watch(selected, (entry) => {
  if (!entry) selectedId.value = null;
});

function newEntry() {
  draft.value = emptyKnowledge(settings.foldersEnabled ? currentFolder.value : null);
}
function edit(entry: Knowledge) {
  draft.value = { ...entry, files: entry.files.map((file) => ({ ...file })) };
}
function onSaved(id: string) {
  draft.value = null;
  selectedId.value = id;
}

useGlobalShortcuts({
  onNew: newEntry,
  onEscape: () => {
    selectedId.value = null;
  },
  // Quasar portals nested dialogs and menus outside this page; only the top overlay handles keys.
  isDialogOpen: () =>
    !!draft.value ||
    (mobile.value && !!selected.value) ||
    !!document.querySelector('.q-dialog, .q-menu'),
});
onBeforeRouteLeave(() => editor.value?.requestLeave() ?? !draft.value);
onBeforeMount(() => store.loadKnowledge());
</script>

<style scoped>
.knowledge-list {
  min-width: 0;
  padding-bottom: 4.5rem;
}
.knowledge-mobile-detail {
  width: min(100%, 38rem);
}
.knowledge-list-title {
  overflow-wrap: anywhere;
}
.knowledge-selected {
  color: var(--it-nav-active-text);
  background: var(--it-surface-strong);
}
</style>
