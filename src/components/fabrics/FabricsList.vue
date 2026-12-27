<template>
  <!--
    FabricsList.vue
    Zeigt alle sichtbaren Stoffe als Karten im Raster. Zusätzlich ein Umschalter,
    der den „Papierkorb" (ausgeblendete, weil noch verwendete Stoffe) zeigt und
    das Wiederherstellen erlaubt.
  -->
  <div class="column" style="position: relative; min-height: 200px">
    <LoadingOverlay
      :loading="fabricStore.isLoading && fabricStore.fabrics.length === 0"
      :label="t('fabrics.loading')"
      :absolute="true"
    />

    <div v-if="!fabricStore.isLoading || fabricStore.fabrics.length > 0" class="column">
      <!-- Papierkorb-Umschalter -->
      <div class="row justify-end q-px-sm">
        <q-btn
          flat
          dense
          no-caps
          :icon="showHidden ? 'visibility_off' : 'delete_sweep'"
          :label="showHidden ? t('fabrics.hideHidden') : t('fabrics.showHidden')"
          @click="toggleHidden"
        />
      </div>

      <!-- Papierkorb: ausgeblendete Stoffe, die noch in Projekten verwendet werden -->
      <div v-if="showHidden" class="q-px-sm q-pb-sm">
        <div class="text-subtitle2 text-weight-bold q-mb-xs">{{ t('fabrics.trash') }}</div>
        <p class="text-caption text-muted q-mb-sm">{{ t('fabrics.trashHint') }}</p>
        <q-list v-if="fabricStore.hiddenFabrics.length > 0" class="glass border-radius-all">
          <q-item v-for="fab in fabricStore.hiddenFabrics" :key="'hf-' + fab.id">
            <q-item-section avatar>
              <q-avatar rounded size="40px">
                <q-img v-if="thumb(fab)" :src="thumb(fab)" fit="cover" />
                <q-icon v-else name="inventory_2" size="20px" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ fab.name || '—' }}</q-item-label>
              <q-item-label caption>{{
                formatLength(fab.length, settings.lengthUnit)
              }}</q-item-label>
            </q-item-section>
            <q-item-section side>
              <q-btn
                flat
                dense
                no-caps
                color="primary"
                icon="restore_from_trash"
                :label="t('fabrics.restore')"
                @click="restore(fab)"
              />
            </q-item-section>
          </q-item>
        </q-list>
        <div v-else class="text-caption text-muted q-pa-md">{{ t('fabrics.trashEmpty') }}</div>
      </div>

      <!-- Leerzustand -->
      <div v-if="fabricStore.fabrics.length === 0" class="empty-state text-center q-pa-xl">
        <q-icon name="inventory_2" size="3.5rem" color="grey-5" />
        <div class="empty-title q-mt-md">{{ t('fabrics.empty') }}</div>
        <div class="text-muted q-mt-xs">{{ t('fabrics.emptyHint') }}</div>
      </div>

      <!-- Stoff-Karten im Raster -->
      <div v-else class="row q-col-gutter-sm q-pa-sm">
        <div
          v-for="fabric in fabricStore.fabrics"
          :key="fabric.id ?? `fabric-${fabric.name}`"
          class="col-xs-12 col-sm-6 col-md-4 col-lg-3"
        >
          <FabricCard :fabric="fabric" />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * @file FabricsList.vue
 *
 * Listet alle sichtbaren Stoffe als Karten auf und bietet einen Papierkorb für
 * ausgeblendete Stoffe (mit Wiederherstellen). Nutzt den `fabricStore`.
 */
import { useFabricStore } from 'src/stores/fabricStore';
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { useSettingsStore } from 'src/stores/settingsStore';
import FabricCard from './FabricCard.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { onBeforeMount, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { formatLength } from 'src/utils';
import type { Fabric } from 'src/types/extendedFabric';

const { t } = useI18n();
const fabricStore = useFabricStore();
const kindOfFabricStore = useKindOfFabricStore();
const fabricXProjectStore = useFabricXProject();
const settings = useSettingsStore();

/** Whether the "trash" (hidden fabrics) is shown. */
const showHidden = ref(false);

/** Thumbnail source for a fabric (preview preferred, original as fallback). */
const thumb = (fabric: Fabric): string | undefined => {
  const path = fabric.fotoPreviewPath ?? fabric.fotoPath;
  return path ? convertFileSrc(path) : undefined;
};

const toggleHidden = async () => {
  showHidden.value = !showHidden.value;
  // Refresh (and purge hidden+unused) when opening the trash.
  if (showHidden.value) await fabricStore.loadFabrics(true);
};

const restore = async (fabric: Fabric) => {
  await fabricStore.restoreFabric(fabric);
};

onBeforeMount(async () => {
  // Load related data once here (not per card) so the list shows without extra requests.
  await Promise.all([
    fabricStore.loadFabrics(),
    kindOfFabricStore.loadKindOfFabrics(),
    fabricXProjectStore.loadingFabricXProject(),
  ]);
});
</script>

<style scoped>
.empty-title {
  font-size: 1.05rem;
  font-weight: 600;
  color: var(--it-text);
}
.text-muted {
  color: var(--it-text-muted);
}
</style>
