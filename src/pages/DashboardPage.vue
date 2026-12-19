<!--
DashboardPage.vue — Startseite/Übersicht für Iron Thread.

Zeigt einen Schnellüberblick über den gesamten Bestand:
- Statistik-Kacheln (Stoffe, Schnittmuster, Projekte) – klickbar
- Zuletzt hinzugefügte Einträge
- Stoffe mit knappem Restbestand
- Aktive Projekte
- Schnellzugriff-Buttons (FABs) zum Anlegen neuer Einträge
-->
<template>
  <q-page class="dashboard-page q-pa-md">
    <!-- Willkommen -->
    <div class="q-mb-md">
      <h1 class="welcome-title q-my-none">{{ t('dashboard.welcome') }}</h1>
      <p class="welcome-subtitle text-weight-regular q-my-xs">{{ t('dashboard.subtitle') }}</p>
    </div>

    <!-- Statistik-Kacheln -->
    <div class="row q-col-gutter-md q-mb-lg">
      <div class="col-xs-12 col-sm-4">
        <q-card
          class="glass glass-strong stat-card clickable"
          flat
          v-ripple
          role="button"
          :aria-label="t('dashboard.fabrics')"
          @click="navigateTo('/fabrics')"
        >
          <q-card-section class="row items-center no-wrap">
            <q-icon name="inventory_2" size="40px" class="stat-icon text-primary q-mr-md" />
            <div>
              <div class="stat-number">{{ fabricStore.fabrics.length }}</div>
              <div class="stat-label">{{ t('dashboard.fabrics') }}</div>
              <div class="stat-hint">{{ t('dashboard.fabricsHint') }}</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
      <div class="col-xs-12 col-sm-4">
        <q-card
          class="glass glass-strong stat-card clickable"
          flat
          v-ripple
          role="button"
          :aria-label="t('dashboard.patterns')"
          @click="navigateTo('/patterns')"
        >
          <q-card-section class="row items-center no-wrap">
            <q-icon name="content_paste" size="40px" class="stat-icon text-secondary q-mr-md" />
            <div>
              <div class="stat-number">{{ patternStore.patterns.length }}</div>
              <div class="stat-label">{{ t('dashboard.patterns') }}</div>
              <div class="stat-hint">{{ t('dashboard.patternsHint') }}</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
      <div class="col-xs-12 col-sm-4">
        <q-card
          class="glass glass-strong stat-card clickable"
          flat
          v-ripple
          role="button"
          :aria-label="t('dashboard.projects')"
          @click="navigateTo('/projects')"
        >
          <q-card-section class="row items-center no-wrap">
            <q-icon name="folder" size="40px" class="stat-icon text-accent q-mr-md" />
            <div>
              <div class="stat-number">{{ projectStore.projects.length }}</div>
              <div class="stat-label">{{ t('dashboard.projects') }}</div>
              <div class="stat-hint">{{ t('dashboard.projectsHint') }}</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
    </div>

    <!-- Zuletzt hinzugefügt -->
    <h2 class="section-title q-mt-lg q-mb-sm">{{ t('nav.dashboard') }}</h2>
    <div class="row q-col-gutter-md q-mb-lg">
      <!-- Stoffe -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-primary q-mb-xs">
              <q-icon name="inventory_2" size="18px" class="q-mr-xs" /> {{ t('dashboard.fabrics') }}
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item
              v-for="fab in recentFabrics"
              :key="'rf-' + fab.id"
              class="recent-item clickable"
              v-ripple
              @click="navigateTo('/fabrics')"
            >
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-img
                    v-if="fabricThumb(fab)"
                    :src="fabricThumb(fab)"
                    class="thumbnail-img"
                    fit="cover"
                  />
                  <q-icon v-else name="image" size="24px" color="grey-4" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{
                  fab.name || t('fabrics.noPhoto')
                }}</q-item-label>
                <q-item-label caption>{{
                  formatLength(fab.length, settings.lengthUnit)
                }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentFabrics.length === 0" class="justify-center">
              <q-item-section class="text-center text-muted">{{
                t('fabrics.empty')
              }}</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>

      <!-- Schnittmuster -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-secondary q-mb-xs">
              <q-icon name="content_paste" size="18px" class="q-mr-xs" />
              {{ t('dashboard.patterns') }}
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item
              v-for="pat in recentPatterns"
              :key="'rp-' + pat.id"
              class="recent-item clickable"
              v-ripple
              @click="navigateTo('/patterns')"
            >
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-icon name="picture_as_pdf" size="24px" color="grey-5" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{ pat.name || '—' }}</q-item-label>
                <q-item-label caption>{{ pat.designer || '—' }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentPatterns.length === 0" class="justify-center">
              <q-item-section class="text-center text-muted">{{
                t('patterns.empty')
              }}</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>

      <!-- Projekte -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-accent q-mb-xs">
              <q-icon name="folder" size="18px" class="q-mr-xs" /> {{ t('dashboard.projects') }}
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item
              v-for="proj in recentProjects"
              :key="'rproj-' + proj.id"
              class="recent-item clickable"
              v-ripple
              @click="navigateTo('/projects')"
            >
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-img
                    v-if="proj.fotoPaths && proj.fotoPaths.length > 0"
                    :src="convertFileSrc(proj.fotoPaths[0]!)"
                    class="thumbnail-img"
                    fit="cover"
                  />
                  <q-icon v-else name="folder_open" size="24px" color="grey-4" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{ proj.name || '—' }}</q-item-label>
                <q-item-label caption>{{
                  formatCurrency(proj.totalCosts, settings.currency, settings.locale)
                }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentProjects.length === 0" class="justify-center">
              <q-item-section class="text-center text-muted">{{
                t('projects.empty')
              }}</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>
    </div>

    <!-- Knapper Bestand -->
    <q-card class="glass border-radius-all q-mb-lg" flat>
      <q-card-section>
        <div class="text-subtitle1 text-weight-bold text-warning q-mb-sm">
          <q-icon name="warning" size="20px" class="q-mr-xs" /> {{ t('dashboard.lowStock') }}
          <q-badge color="warning" class="q-ml-sm" text-color="dark">{{
            lowStockFabrics.length
          }}</q-badge>
        </div>
        <div class="text-caption text-muted">
          {{
            t('dashboard.lowStockHint', {
              threshold: formatLength(LOW_STOCK_THRESHOLD, settings.lengthUnit),
            })
          }}
        </div>
      </q-card-section>
      <q-card-section class="q-pt-none" v-if="lowStockFabrics.length > 0">
        <q-list dense separator>
          <q-item
            v-for="fab in lowStockFabrics"
            :key="'ls-' + fab.id"
            class="low-stock-item clickable"
            v-ripple
            @click="navigateTo('/fabrics')"
          >
            <q-item-section avatar>
              <q-avatar rounded size="40px" class="thumbnail-avatar">
                <q-img
                  v-if="fabricThumb(fab)"
                  :src="fabricThumb(fab)"
                  class="thumbnail-img"
                  fit="cover"
                />
                <q-icon v-else name="image" size="24px" color="grey-4" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label class="text-weight-medium">
                <q-icon name="warning" size="16px" color="orange" class="q-mr-xs" />
                {{ fab.name || '—' }}
              </q-item-label>
              <q-item-label caption>{{ fab.producer || '—' }}</q-item-label>
            </q-item-section>
            <q-item-section side>
              <div class="column items-end">
                <span class="text-caption text-muted"
                  >{{ formatLength(fab.remainingLength, settings.lengthUnit) }}
                  {{ t('fabrics.remaining') }}</span
                >
              </div>
            </q-item-section>
          </q-item>
        </q-list>
      </q-card-section>
      <q-card-section class="q-pt-none text-center" v-else>
        <q-icon name="check_circle" size="32px" color="positive" />
        <p class="q-mt-xs text-muted">{{ t('dashboard.lowStockEmpty') }}</p>
      </q-card-section>
    </q-card>

    <!-- Aktive Projekte -->
    <h2 class="section-title q-mt-lg q-mb-sm">{{ t('projects.title') }}</h2>
    <div class="row q-col-gutter-md q-mb-lg">
      <div v-for="proj in activeProjects" :key="'ap-' + proj.id" class="col-xs-12 col-md-4">
        <q-card
          class="glass border-radius-all project-card clickable"
          flat
          v-ripple
          @click="navigateTo('/projects')"
        >
          <q-img
            v-if="proj.fotoPaths && proj.fotoPaths.length > 0"
            :src="convertFileSrc(proj.fotoPaths[0]!)"
            class="project-card-image border-radius-top"
            fit="cover"
            height="140px"
          >
            <div class="absolute-bottom text-subtitle2 text-weight-bold">{{ proj.name }}</div>
          </q-img>
          <q-card-section
            v-else
            class="project-card-noimage border-radius-top column items-center justify-center"
          >
            <q-icon name="folder_open" size="48px" color="grey-3" />
            <div class="text-subtitle2 text-weight-bold q-mt-sm">{{ proj.name }}</div>
          </q-card-section>
          <q-card-section class="q-py-sm row justify-between items-center">
            <span class="text-caption text-muted"
              >{{ t('fields.size') }}: {{ proj.size ?? '—' }}</span
            >
            <span class="text-weight-bold text-primary">{{
              formatCurrency(proj.totalCosts, settings.currency, settings.locale)
            }}</span>
          </q-card-section>
        </q-card>
      </div>
      <div v-if="activeProjects.length === 0" class="col-12 text-center q-py-lg">
        <q-icon name="construction" size="40px" color="grey-4" />
        <p class="q-mt-sm text-muted">{{ t('projects.empty') }}</p>
      </div>
    </div>

    <!-- Schnellzugriff -->
    <q-page-sticky position="bottom-right" :offset="[18, 100]">
      <div class="column q-gutter-sm items-end">
        <q-btn
          class="glass-bg-primary fab-glass"
          fab
          icon="inventory_2"
          :aria-label="t('fabrics.new')"
          @click="openAddFabricDialog"
        >
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">{{
            t('fabrics.new')
          }}</q-tooltip>
        </q-btn>
        <q-btn
          class="glass-bg-secondary fab-glass"
          fab
          icon="content_paste"
          :aria-label="t('patterns.new')"
          @click="openAddPatternDialog"
        >
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">{{
            t('patterns.new')
          }}</q-tooltip>
        </q-btn>
        <q-btn
          class="glass-bg-accent fab-glass"
          fab
          icon="folder"
          :aria-label="t('projects.new')"
          @click="openAddProjectDialog"
        >
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">{{
            t('projects.new')
          }}</q-tooltip>
        </q-btn>
      </div>
    </q-page-sticky>

    <!-- Hinzufügen-Dialoge -->
    <q-dialog v-model="showAddFabricDialog">
      <GenericInputs
        v-model="newFabric"
        :schema="fabricSchema"
        :loading="saving"
        :loading-label="t('common.saving')"
        @save="saveFabric"
        @cancel="cancelAddFabric"
        :title="t('fabrics.new')"
      />
    </q-dialog>
    <q-dialog v-model="showAddPatternDialog">
      <GenericInputs
        v-model="newPattern"
        :schema="patternSchema"
        :loading="saving"
        :loading-label="t('common.saving')"
        @save="savePattern"
        @cancel="cancelAddPattern"
        :title="t('patterns.new')"
      />
    </q-dialog>
    <q-dialog v-model="showAddProjectDialog">
      <GenericInputs
        v-model="newProject"
        :schema="projectSchema"
        :loading="saving"
        :loading-label="t('common.saving')"
        @save="saveProject"
        @cancel="cancelAddProject"
        :title="t('projects.new')"
      />
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
/**
 * DashboardPage — zentrale Übersichtsseite der Iron-Thread-Anwendung.
 *
 * Lädt beim Mounten alle Daten aus den Pinia-Stores und stellt sie
 * in übersichtlichen Dashboard-Komponenten dar. Alle relevanten Elemente
 * sind klickbar und navigieren per Vue-Router zur entsprechenden Detailseite.
 */

import { onBeforeMount, ref, computed } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { convertFileSrc } from '@tauri-apps/api/core';
import { debug } from '@tauri-apps/plugin-log';

// Stores
import { useFabricStore } from 'src/stores/fabricStore';
import { useFabricXProject } from 'src/stores/fabricXProject';
import { usePatternStore } from 'src/stores/patternStore';
import { useProjectStore } from 'src/stores/projectStore';

// Types
import type { Fabric } from 'src/types/extendedFabric';
import type { Pattern } from 'src/types/extendedPattern';
import type { Project } from 'src/types/extendenProject';

// Low-Stock-Logik (geteilt mit FabricCard.vue)
import {
  LOW_STOCK_ABSOLUTE_METERS as LOW_STOCK_THRESHOLD,
  computeFabricStockUsage,
  isFabricLowStock,
} from 'src/utils/fabricStock';

// Models (Schema + Empty + Save/Cancel-Helper)
import {
  schema as fabricSchema,
  emptyFabric,
  emitSave as fabricSave,
  emitCancel as fabricCancel,
} from 'src/components/fabrics/models';
import {
  schema as patternSchema,
  emptyPattern,
  emitSave as patternSave,
  emitCancel as patternCancel,
} from 'src/components/patterns/models';
import {
  schema as projectSchema,
  emptyProject,
  emitSave as projectSave,
  emitCancel as projectCancel,
} from 'src/components/projects/models';

// Generic Inputs
import GenericInputs from 'src/components/generic/GenericInputs.vue';
import { useSettingsStore } from 'src/stores/settingsStore';
import { formatCurrency, formatLength } from 'src/utils';

const { t } = useI18n();
const settings = useSettingsStore();
const router = useRouter();

/** Navigiert zur angegebenen Route. */
const navigateTo = (path: string): void => {
  router.push(path);
};

const fabricStore = useFabricStore();
const fabricXProjectStore = useFabricXProject();
const patternStore = usePatternStore();
const projectStore = useProjectStore();

onBeforeMount(async () => {
  await debug('DashboardPage: loading all stores');
  await Promise.all([
    fabricStore.loadFabrics(),
    fabricXProjectStore.loadingFabricXProject(),
    patternStore.loadPatterns(),
    projectStore.loadProjects(),
  ]);
  await debug('DashboardPage: all stores loaded');
});

/** Ein Low-Stock-Eintrag: Stoff inkl. berechneter Bestandskennzahlen. */
type LowStockFabric = Fabric & {
  usedLength: number;
  remainingLength: number;
};

const lowStockFabrics = computed<LowStockFabric[]>(() =>
  fabricStore.fabrics
    .map((fabric) => {
      const usedLength = fabricXProjectStore.getUsageByFabricId(fabric.id);
      const { remainingLength } = computeFabricStockUsage(fabric.length ?? 0, usedLength);
      return { ...fabric, usedLength, remainingLength };
    })
    .filter((fabric) => isFabricLowStock(fabric.length ?? 0, fabric.remainingLength))
    .sort((a, b) => a.remainingLength - b.remainingLength),
);

const recentFabrics = computed<Fabric[]>(() =>
  [...fabricStore.fabrics].sort((a, b) => b.id - a.id).slice(0, 5),
);
const recentPatterns = computed<Pattern[]>(() =>
  [...patternStore.patterns].sort((a, b) => b.id - a.id).slice(0, 5),
);
const recentProjects = computed<Project[]>(() =>
  [...projectStore.projects].sort((a, b) => b.id - a.id).slice(0, 5),
);

const activeProjects = computed<Project[]>(() =>
  [...projectStore.projects].sort((a, b) => b.id - a.id).slice(0, 3),
);

/** Thumbnail source for a fabric (downscaled preview preferred, original as fallback). */
const fabricThumb = (fabric: Fabric): string | undefined => {
  const path = fabric.fotoPreviewPath ?? fabric.fotoPath;
  return path ? convertFileSrc(path) : undefined;
};

const showAddFabricDialog = ref(false);
const showAddPatternDialog = ref(false);
const showAddProjectDialog = ref(false);

/** Whether one of the quick-add dialogs is currently saving (drives the spinner). */
const saving = ref(false);

const newFabric = ref<Fabric>({ ...emptyFabric });
const newPattern = ref<Pattern>({ ...emptyPattern });
const newProject = ref<Project>({ ...emptyProject });

const openAddFabricDialog = () => {
  newFabric.value = { ...emptyFabric };
  showAddFabricDialog.value = true;
};
const openAddPatternDialog = () => {
  newPattern.value = { ...emptyPattern };
  showAddPatternDialog.value = true;
};
const openAddProjectDialog = () => {
  newProject.value = { ...emptyProject };
  showAddProjectDialog.value = true;
};

const saveFabric = async (fabric: Fabric) => {
  saving.value = true;
  try {
    // Photo file streamed to disk by GenericInputs before emit.
    await fabricSave(fabric, showAddFabricDialog);
  } finally {
    saving.value = false;
  }
};

const savePattern = async (pattern: Pattern, file: File | undefined = undefined) => {
  saving.value = true;
  try {
    const { savePdfToDisk: savePatternPdf, generatePdfThumbnail } = await import('src/utils');
    if (file) {
      pattern.filePath = await savePatternPdf(file);
      await generatePdfThumbnail(pattern.filePath);
    }
    await patternSave(pattern, showAddPatternDialog);
  } finally {
    saving.value = false;
  }
};

const saveProject = async (project: Project) => {
  saving.value = true;
  try {
    // New photos are streamed to disk by GenericInputs before emit.
    await projectSave(project, undefined, showAddProjectDialog);
  } finally {
    saving.value = false;
  }
};

const cancelAddFabric = () => fabricCancel(undefined, showAddFabricDialog);
const cancelAddPattern = () => patternCancel(undefined, showAddPatternDialog);
const cancelAddProject = () => projectCancel(undefined, showAddProjectDialog);
</script>

<style lang="scss" scoped>
.dashboard-page {
  max-width: 1100px;
  margin: 0 auto;
}

.welcome-title {
  font-size: 1.6rem;
  font-weight: 700;
  color: var(--it-text);
}

.welcome-subtitle {
  color: var(--it-text-muted);
}

.clickable {
  cursor: pointer;
}

.stat-card {
  transition: transform var(--it-dur) var(--it-ease);
  &:hover {
    transform: translateY(-3px);
  }
}
.stat-icon {
  filter: drop-shadow(0 2px 6px rgba(109, 77, 242, 0.25));
}
.stat-number {
  font-size: 2rem;
  font-weight: 700;
  line-height: 1.1;
  color: var(--it-text);
}
.stat-label {
  font-size: 0.85rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--it-text);
}
.stat-hint {
  font-size: 0.72rem;
  color: var(--it-text-muted);
}

.section-title {
  font-weight: 700;
  font-size: 1.1rem;
  letter-spacing: 0.02em;
  color: var(--it-text);
  border-bottom: 1px solid var(--it-border-soft);
  padding-bottom: 6px;
}

.text-muted {
  color: var(--it-text-muted);
}

.recent-list .recent-item,
.low-stock-item {
  border-radius: var(--it-radius-sm);
  margin: 2px 4px;
  transition: background 0.2s ease;
  &:hover {
    background: var(--it-surface-soft);
  }
}
.thumbnail-avatar {
  overflow: hidden;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.08);
}
.thumbnail-img {
  width: 100%;
  height: 100%;
}
.project-card {
  transition: transform var(--it-dur) var(--it-ease);
  &:hover {
    transform: translateY(-3px);
  }
}
.project-card-image {
  border-radius: var(--it-radius) var(--it-radius) 0 0;
}
.project-card-noimage {
  height: 140px;
  background: var(--it-surface-soft);
}
.q-page-sticky .column {
  pointer-events: auto;
}
</style>
