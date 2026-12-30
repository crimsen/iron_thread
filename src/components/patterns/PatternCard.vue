<!--
PatternCard.vue - Card component for displaying a sewing pattern.

Shows pattern details. A click (or Enter/Space) reports the pattern via
`activate` to the page, which owns selection and dialog. The standalone PDF
preview action must not trigger selection.
-->
<template>
  <q-card
    class="glass q-ma-sm border-radius-all card-fill pattern-card"
    :class="{ 'selected-card': selected }"
    v-ripple
    tabindex="0"
    role="button"
    data-focusable-card
    @click="activate"
    @keydown.enter.self="activate"
    @keydown.space.self.prevent="activate"
    style="position: relative"
  >
    <LoadingOverlay :loading="isActionLoading" :label="t('common.saving')" :absolute="true" />

    <q-card-section horizontal>
      <div class="col-auto">
        <!-- PDF thumbnail preview or fallback icon -->
        <PdfThumbnail
          v-if="pattern.filePaths && pattern.filePaths.length > 0"
          :filePath="pattern.filePaths[0] ?? null"
          :fileCount="pattern.filePaths.length"
          @preview="openPdfPreview"
        />
        <div
          v-else
          class="thumpnail border-radius-left column items-center justify-center bg-grey-3"
          style="width: 100px; height: 100px"
        >
          <q-icon name="picture_as_pdf" size="40px" color="grey-5" />
        </div>
      </div>

      <div class="col pattern-card-details">
        <div class="pattern-card-fields">
          <div class="q-px-sm q-py-xs">
            <FolderPath
              scope="pattern"
              :folder-id="pattern.folderId"
              :enabled="settings.foldersEnabled"
            />
            <q-input readonly :modelValue="pattern.name || '—'" :label="t('fields.name')" />
            <div v-if="pattern.sizes && pattern.sizes.length > 0" class="q-mt-xs">
              <div class="text-caption text-muted">{{ t('fields.sizes') }}</div>
              <SizeChipsView :sizes="pattern.sizes" :limit="6" collapsed />
            </div>
            <div v-if="pattern.categories?.length" class="q-mt-xs">
              <div class="text-caption text-muted">{{ t('fields.categories') }}</div>
              <CategoryChips v-model="pattern.categories" readonly />
            </div>
          </div>
          <div class="q-px-sm q-py-xs">
            <q-input readonly :modelValue="pattern.designer" :label="t('fields.designer')" />
          </div>
          <div class="q-px-sm q-py-xs">
            <q-input
              readonly
              :modelValue="formatCurrency(pattern.price, settings.currency, settings.locale)"
              :label="t('fields.price')"
            />
          </div>
          <div class="q-px-sm q-py-xs">
            <q-chip
              v-if="pattern.projects && pattern.projects.length > 0"
              class="glass-bg-primary glass-text"
            >
              {{ t('fabrics.projects', { count: pattern.projects.length }) }}
            </q-chip>
          </div>
        </div>
      </div>
    </q-card-section>

    <!-- Fußzeile: Aktionen rechts unten, Verschieben-Button in der Ecke. -->
    <div
      v-if="settings.foldersEnabled || (pattern.filePaths && pattern.filePaths.length > 0)"
      class="row items-center justify-end q-pa-xs q-gutter-xs"
    >
      <q-btn
        v-if="pattern.filePaths && pattern.filePaths.length > 0"
        flat
        dense
        size="sm"
        icon="visibility"
        color="primary"
        :label="t('fabrics.preview')"
        @click.stop="openPdfPreview(pattern.filePaths[0] as string)"
      />
      <FolderMoveAction
        scope="pattern"
        :id="pattern.id"
        :name="pattern.name || '—'"
        :enabled="settings.foldersEnabled"
      />
    </div>
  </q-card>

  <!-- PDF Preview dialog -->
  <PdfPreview v-model="showPdfPreview" :filePath="previewPath" />
</template>

<script setup lang="ts">
/**
 * @file PatternCard.vue
 *
 * Karten-Komponente für ein einzelnes Schnittmuster. Meldet per `activate` die
 * Muster-ID an die Seite; Auswahl und Dialog liegen in PatternPage.vue.
 */
import type { Pattern } from 'src/types/extendedPattern';
import { ref, computed, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { useSettingsStore } from 'src/stores/settingsStore';
import { ensurePdfThumbnail, formatCurrency } from 'src/utils';
import LoadingOverlay from '../generic/LoadingOverlay.vue';
import PdfThumbnail from './PdfThumbnail.vue';
import PdfPreview from './PdfPreview.vue';
import SizeChipsView from './SizeChipsView.vue';
import { usePatternStore } from 'src/stores/patternStore';
import FolderPath from 'src/components/folders/FolderPath.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';
import CategoryChips from './CategoryChips.vue';

const { t } = useI18n();
const settings = useSettingsStore();

const props = defineProps<{ pattern: Pattern; readonly?: boolean; selected?: boolean }>();
const emits = defineEmits<{ activate: [id: string] }>();

/** Meldet das Muster an die Seite. Im `readonly`-Modus bleibt die Karte passiv. */
const activate = () => {
  if (props.readonly) return;
  emits('activate', props.pattern.id);
};

/** State for the PDF preview dialog */
const showPdfPreview = ref(false);
const previewPath = ref<string | null>(null);

/** Reactive loading state from the pattern store. */
const patternStore = usePatternStore();
const isActionLoading = computed(() => patternStore.isSaving || patternStore.isDeleting);

/** Open the full PDF preview dialog for the given file path */
const openPdfPreview = (path: string) => {
  previewPath.value = path;
  showPdfPreview.value = true;
};

// Heal missing thumbnails of this pattern's PDFs on mount, sequentially so several
// PDFs are not rendered at once; the once-per-session guard dedupes pattern cards.
onMounted(async () => {
  for (const path of props.pattern.filePaths ?? []) await ensurePdfThumbnail(path);
});
</script>
<style lang="scss" scoped>
.card-fill {
  height: 100%;
  // Flex-Spalte: die Fußzeile bleibt unten, auch wenn die Karte gestreckt wird.
  display: flex;
  flex-direction: column;
}
.card-fill > .q-card__section {
  flex: 1 1 auto;
}
// Ausgewählte Karte: Haarlinie + Fokusring (nicht nur Farbe).
.selected-card {
  border: 2px solid var(--it-nav-active-text) !important;
  box-shadow: var(--it-focus-ring);
}
</style>
