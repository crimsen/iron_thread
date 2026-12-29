<template>
  <!--
    FabricCard.vue
    Zeigt eine einzelne Fabric als Karte an. Ein Klick (oder Enter/Space) meldet
    die Fabric über `activate` an die Seite, die Auswahl und Dialog besitzt.
    Während der Lösch-Operation wird ein LoadingOverlay eingeblendet.
  -->
  <div style="position: relative">
    <LoadingOverlay
      :loading="fabricStore.isDeleting"
      :label="t('common.deleting')"
      :absolute="true"
    />

    <q-card
      class="glass q-ma-sm border-radius-all fabric-card"
      :class="{ 'stock-low-card': isLowStock, 'selected-card': selected }"
      v-ripple
      tabindex="0"
      role="button"
      data-focusable-card
      @click="activate"
      @keydown.enter.self="activate"
      @keydown.space.self.prevent="activate"
      style="position: relative"
    >
      <q-card-section horizontal>
        <!-- Fabric-Foto / Thumbnail -->
        <div class="col-auto">
          <q-img
            class="thumpnail border-radius-left"
            :src="image"
            style="width: 100px; height: 100px"
          />
        </div>

        <div class="col">
          <!-- Name -->
          <div class="row full-width">
            <div class="col-12 q-px-sm q-py-xs">
              <div class="text-h6 text-weight-bold text-primary">
                {{ fabric.name || '—' }}
              </div>
            </div>
          </div>

          <!-- Metadaten: adaptives Gitter (1 Spalte bei schmaler Karte, sonst 2). -->
          <div class="fabric-card-fields">
            <div class="q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(fabric.length, settings.lengthUnit)"
                :label="`${t('fields.length')} (${settings.lengthUnit})`"
                dense
              />
            </div>
            <div class="q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(fabric.width, settings.widthUnit)"
                :label="`${t('fields.width')} (${settings.widthUnit})`"
                dense
              />
            </div>
            <div class="q-px-sm q-py-xs">
              <q-input readonly :modelValue="fabric.producer" :label="t('fields.producer')" dense />
            </div>
            <div class="q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="kindOfFabric ? kindOfFabricName(kindOfFabric, t) : ''"
                :label="t('fields.kindOfFabric')"
                dense
              />
            </div>

            <!-- Verbrauch / Restbestand -->
            <div class="q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(usedLength, settings.lengthUnit)"
                :label="`${t('fabrics.used')} (${settings.lengthUnit})`"
                dense
              />
            </div>
            <div class="q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(remainingLength, settings.lengthUnit)"
                :label="`${t('fabrics.remaining')} (${settings.lengthUnit})`"
                dense
              >
                <template v-slot:append>
                  <q-icon v-if="isLowStock" name="warning" color="orange" class="cursor-pointer">
                    <q-tooltip>{{
                      t('fabrics.lowStockTooltip', {
                        amount: formatLength(remainingLength, settings.lengthUnit),
                      })
                    }}</q-tooltip>
                  </q-icon>
                </template>
              </q-input>
            </div>
          </div>

          <!-- Chips -->
          <div class="row q-px-sm q-py-xs q-gutter-xs">
            <FolderPath
              scope="fabric"
              :folder-id="fabric.folderId"
              :enabled="settings.foldersEnabled"
            />
            <q-chip
              v-if="fabric.costs != null"
              size="sm"
              color="secondary"
              text-color="white"
              icon="euro"
            >
              {{
                formatCurrency(
                  priceFromMeters(fabric.costs, settings.lengthUnit),
                  settings.currency,
                  settings.locale,
                )
              }}
              / {{ settings.lengthUnit }}
            </q-chip>
            <q-chip
              v-if="fabric.totalCosts != null"
              size="sm"
              color="accent"
              text-color="white"
              icon="euro"
            >
              {{ t('fabrics.total') }}:
              {{ formatCurrency(fabric.totalCosts, settings.currency, settings.locale) }}
            </q-chip>
            <q-chip
              v-if="fabric.projects && fabric.projects.length > 0"
              size="sm"
              color="primary"
              text-color="white"
              icon="construction"
            >
              {{ t('fabrics.projects', { count: fabric.projects.length }) }}
            </q-chip>
            <q-chip v-if="isLowStock" size="sm" color="orange" text-color="white" icon="warning">
              {{ t('fabrics.lowStock') }}
            </q-chip>
          </div>
        </div>
      </q-card-section>

      <!-- Fußzeile: Aktionen rechts unten, Verschieben-Button in der Ecke. -->
      <div
        v-if="settings.foldersEnabled || fabric.fotoPath"
        class="row items-center justify-end q-pa-xs q-gutter-xs"
      >
        <q-btn
          v-if="fabric.fotoPath"
          flat
          dense
          size="sm"
          icon="image"
          color="primary"
          :label="t('fields.fotoPath')"
          @click.stop="activate"
        />
        <FolderMoveAction
          scope="fabric"
          :id="fabric.id"
          :name="fabric.name || '—'"
          :enabled="settings.foldersEnabled"
        />
      </div>
    </q-card>
  </div>
</template>

<script setup lang="ts">
/**
 * @file FabricCard.vue
 *
 * Karten-Komponente für eine einzelne Fabric. Meldet per `activate` die
 * Fabric-ID an die Seite; Auswahl und Dialog liegen in FabricPage.vue.
 */
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { kindOfFabricName } from '../kindOfFabric/models';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency, formatLength, formatUnitValue, priceFromMeters } from 'src/utils';
import { isFabricLowStock } from 'src/utils/fabricStock';
import FolderPath from 'src/components/folders/FolderPath.vue';
import FolderMoveAction from 'src/components/folders/FolderMoveAction.vue';

const { t } = useI18n();
const settings = useSettingsStore();

// ─── Stores ──────────────────────────────────────────────────
const kindOfFabricStore = useKindOfFabricStore();
const fabricXProjectStore = useFabricXProject();
const fabricStore = useFabricStore();

// ─── Props ───────────────────────────────────────────────────
const props = defineProps<{ fabric: Fabric; readonly?: boolean; selected?: boolean }>();
const emits = defineEmits<{ activate: [id: string] }>();

/** Meldet die Fabric an die Seite. Im `readonly`-Modus bleibt die Karte passiv. */
const activate = () => {
  if (props.readonly) return;
  emits('activate', props.fabric.id);
};

// ─── Reaktive Werte ──────────────────────────────────────────
const kindOfFabric = computed(() => {
  return kindOfFabricStore.getKindOfFabricById(props.fabric.kindOfFabricId || '');
});

const image = computed(() => {
  const preview = props.fabric.fotoPreviewPath ?? props.fabric.fotoPath;
  if (preview) {
    return convertFileSrc(preview);
  }
  return '/upload_fabric.png';
});

// ─── Berechnungen für Verbrauch / Restbestand ────────────────
const usedLength = computed(() => {
  return fabricXProjectStore.getUsageByFabricId(props.fabric.id || '');
});

const remainingLength = computed(() => {
  return Math.max(0, (props.fabric.length ?? 0) - usedLength.value);
});

const isLowStock = computed(() => {
  return isFabricLowStock(props.fabric.length ?? 0, remainingLength.value);
});
</script>
<style lang="scss" scoped>
.fabric-card {
  height: 100%;
  // Flex-Spalte: die Fußzeile bleibt am unteren Kartenrand, auch wenn die Karte
  // (im Raster) höher gestreckt wird.
  display: flex;
  flex-direction: column;
}
.fabric-card > .q-card__section {
  flex: 1 1 auto;
}
// Adaptives Feld-Gitter: eine Spalte, wenn die Karte schmal ist (dann volle
// Breite, damit Labels/Werte nicht abgeschnitten werden), sonst zwei.
.fabric-card-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
}
.fabric-card-fields > * {
  min-width: 0;
}
.stock-low-card {
  border: 2px solid var(--q-warning) !important;
  box-shadow: 0 0 8px var(--q-warning);
}
// Ausgewählte Karte: Haarlinie + Fokusring (nicht nur Farbe).
.selected-card {
  border: 2px solid var(--it-nav-active-text) !important;
  box-shadow: var(--it-focus-ring);
}
</style>
