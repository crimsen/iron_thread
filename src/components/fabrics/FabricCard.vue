<template>
  <!--
    FabricCard.vue
    Zeigt eine einzelne Fabric als Karte an. Bei Klick öffnet sich ein Dialog
    zum Bearbeiten/Löschen. Während der Speicher- und Lösch-Operationen wird
    ein LoadingOverlay eingeblendet.
  -->
  <div style="position: relative">
    <LoadingOverlay :loading="localSaving" :label="t('common.saving')" :absolute="true" />
    <LoadingOverlay
      :loading="fabricStore.isDeleting"
      :label="t('common.deleting')"
      :absolute="true"
    />

    <q-card
      class="glass q-ma-sm border-radius-all fabric-card"
      :class="{ 'stock-low-card': isLowStock }"
      v-ripple
      @click="openFabric"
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

          <!-- Metadaten -->
          <div class="row full-width justify-center">
            <div class="col-6 q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(fabric.length, settings.lengthUnit)"
                :label="`${t('fields.length')} (${settings.lengthUnit})`"
                dense
              />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(fabric.width, settings.widthUnit)"
                :label="`${t('fields.width')} (${settings.widthUnit})`"
                dense
              />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input readonly :modelValue="fabric.producer" :label="t('fields.producer')" dense />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="kindOfFabric ? kindOfFabricName(kindOfFabric, t) : ''"
                :label="t('fields.kindOfFabric')"
                dense
              />
            </div>

            <!-- Verbrauch / Restbestand -->
            <div class="col-6 q-px-sm q-py-xs">
              <q-input
                readonly
                :modelValue="formatUnitValue(usedLength, settings.lengthUnit)"
                :label="`${t('fabrics.used')} (${settings.lengthUnit})`"
                dense
              />
            </div>
            <div class="col-6 q-px-sm q-py-xs">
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

      <!-- Quick-Action: Foto anzeigen -->
      <div v-if="fabric.fotoPath" class="row justify-end q-pa-xs q-gutter-xs">
        <q-btn
          flat
          dense
          size="sm"
          icon="image"
          color="primary"
          :label="t('fields.fotoPath')"
          @click.stop="openFabric"
        />
      </div>
    </q-card>

    <q-dialog v-model="showDialog" v-if="modifyFabric">
      <GenericInputs
        v-model="modifyFabric"
        :schema="schema"
        :readonly="mode === 'view'"
        @save="save"
        @cancel="cancel"
        @delete="deleteFabric"
        @edit="mode = 'edit'"
        deletable
      />
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
/**
 * @file FabricCard.vue
 *
 * Karten-Komponente für eine einzelne Fabric. Enthält einen Dialog zum
 * Bearbeiten/Löschen und zeigt LoadingOverlays während asynchroner
 * Operationen (Speichern inkl. Base64-Konvertierung, Löschen).
 */
import { useKindOfFabricStore } from 'src/stores/kindOfFabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { useFabricStore } from 'src/stores/fabricStore';
import type { Fabric } from 'src/types/extendedFabric';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { Notify } from 'quasar';
import GenericInputs from '../generic/GenericInputs.vue';
import LoadingOverlay from 'src/components/generic/LoadingOverlay.vue';
import { emitSave, schema, emitCancel, emitDelete } from './models';
import { kindOfFabricName } from '../kindOfFabric/models';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency, formatLength, formatUnitValue, priceFromMeters } from 'src/utils';
import { isFabricLowStock } from 'src/utils/fabricStock';

const { t } = useI18n();
const settings = useSettingsStore();

// ─── Stores ──────────────────────────────────────────────────
const kindOfFabricStore = useKindOfFabricStore();
const fabricXProjectStore = useFabricXProject();
const fabricStore = useFabricStore();

// ─── Props ───────────────────────────────────────────────────
const props = defineProps<{ fabric: Fabric; readonly?: boolean }>();

// ─── Lokales Loading für die Save-Operation ──────────────────
const localSaving = ref(false);

// ─── Reaktive Werte ──────────────────────────────────────────
const kindOfFabric = computed(() => {
  return kindOfFabricStore.getKindOfFabricById(props.fabric.kindOfFabricId || -1);
});

const showDialog = ref(false);
const modifyFabric = ref<Fabric>();

/** Dialogstufe: `view` = schreibgeschützte Übersicht, `edit` = Formular. */
const mode = ref<'view' | 'edit'>('view');

/**
 * Öffnet den Dialog mit einer Deep Copy des Fabrics – zunächst als
 * schreibgeschützte Übersicht; „Bearbeiten“ wechselt in den Editier-Modus.
 * Eine Deep Copy verhindert, dass Änderungen am Dialog direkt das
 * Original im Store mutieren.
 */
const openFabric = () => {
  if (props.readonly) return;
  modifyFabric.value = JSON.parse(JSON.stringify(props.fabric));
  mode.value = 'view';
  showDialog.value = true;
};

const image = computed(() => {
  const preview = props.fabric.fotoPreviewPath ?? props.fabric.fotoPath;
  if (preview) {
    return convertFileSrc(preview);
  }
  return '/upload_fabric.png';
});

// ─── Save / Cancel / Delete ──────────────────────────────────
const save = async (fabric: Fabric) => {
  localSaving.value = true;
  try {
    // New files are streamed to disk (and the original kept) by GenericInputs.
    await emitSave(fabric, showDialog);
  } finally {
    localSaving.value = false;
  }
};

const cancel = () => {
  emitCancel(modifyFabric, showDialog);
};

const deleteFabric = async (fabric: Fabric) => {
  const hidden = await emitDelete(fabric, showDialog);
  if (hidden) {
    // The fabric is still used by a project, so it was only hidden.
    Notify.create({
      message: t('fabrics.hiddenNotice'),
      icon: 'visibility_off',
      color: 'primary',
    });
  }
};

// ─── Berechnungen für Verbrauch / Restbestand ────────────────
const usedLength = computed(() => {
  return fabricXProjectStore.getUsageByFabricId(props.fabric.id || -1);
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
}
.stock-low-card {
  border: 2px solid orange !important;
  box-shadow: 0 0 8px rgba(255, 165, 0, 0.5);
}
</style>
