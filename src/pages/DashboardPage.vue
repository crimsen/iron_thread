<!--
DashboardPage.vue — Dashboard-Startseite für Iron Thread.

Bietet einen Schnellüberblick über den gesamten Bestand:
- Hero-Statistik-Kacheln (Anzahl Fabrics, Patterns, Projekte) — klickbar, navigieren zur jeweiligen Seite
- Recently Added (die 5 neuesten Einträge pro Kategorie, sortiert nach ID absteigend) — klickbar, navigieren zur Seite
- Low Stock Fabrics (Stoffe mit length unter einem konfigurierbaren Schwellwert) — klickbar, navigiert zu /fabrics
- Active Projects (die 3 neuesten Projekte mit Gesamtkosten und Hauptfoto) — klickbar, navigiert zu /projects
- Floating Action Buttons zum schnellen Hinzufügen neuer Einträge
-->

<template>
  <q-page class="dashboard-page q-pa-md">
    <!-- Hero-Statistik-Kacheln (3 nebeneinander) — klickbar -->
    <div class="row q-col-gutter-md q-mb-lg">
      <div class="col-xs-12 col-sm-4">
        <q-card class="glass glass-strong stat-card clickable" flat @click="navigateTo('/fabrics')" v-ripple>
          <q-card-section class="row items-center no-wrap">
            <q-icon name="inventory_2" size="40px" class="stat-icon text-primary q-mr-md" />
            <div>
              <div class="stat-number">{{ fabricStore.fabrics.length }}</div>
              <div class="stat-label">Fabrics</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
      <div class="col-xs-12 col-sm-4">
        <q-card class="glass glass-strong stat-card clickable" flat @click="navigateTo('/patterns')" v-ripple>
          <q-card-section class="row items-center no-wrap">
            <q-icon name="content_paste" size="40px" class="stat-icon text-secondary q-mr-md" />
            <div>
              <div class="stat-number">{{ patternStore.patterns.length }}</div>
              <div class="stat-label">Patterns</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
      <div class="col-xs-12 col-sm-4">
        <q-card class="glass glass-strong stat-card clickable" flat @click="navigateTo('/projects')" v-ripple>
          <q-card-section class="row items-center no-wrap">
            <q-icon name="folder" size="40px" class="stat-icon text-accent q-mr-md" />
            <div>
              <div class="stat-number">{{ projectStore.projects.length }}</div>
              <div class="stat-label">Projects</div>
            </div>
          </q-card-section>
        </q-card>
      </div>
    </div>
    <!-- Recently Added -->
    <h6 class="section-title text-grey-8 q-mt-lg q-mb-sm">Recently Added</h6>
    <div class="row q-col-gutter-md q-mb-lg">
      <!-- Fabrics -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-primary q-mb-xs">
              <q-icon name="inventory_2" size="18px" class="q-mr-xs" /> Fabrics
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item v-for="fab in recentFabrics" :key="'rf-' + fab.id" class="recent-item clickable" v-ripple @click="navigateTo('/fabrics')">
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-img v-if="fab.fotoPath" :src="convertFileSrc(fab.fotoPath)" class="thumbnail-img" fit="cover" />
                  <q-icon v-else name="image" size="24px" color="grey-4" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{ fab.name || 'Unnamed' }}</q-item-label>
                <q-item-label caption>{{ fab.length ?? '—' }} m</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentFabrics.length === 0" class="text-grey-5 justify-center">
              <q-item-section class="text-center">No fabrics yet</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>

      <!-- Patterns -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-secondary q-mb-xs">
              <q-icon name="content_paste" size="18px" class="q-mr-xs" /> Patterns
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item v-for="pat in recentPatterns" :key="'rp-' + pat.id" class="recent-item clickable" v-ripple @click="navigateTo('/patterns')">
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-icon name="picture_as_pdf" size="24px" color="grey-5" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{ pat.name || 'Unnamed' }}</q-item-label>
                <q-item-label caption>{{ pat.designer || '—' }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentPatterns.length === 0" class="text-grey-5 justify-center">
              <q-item-section class="text-center">No patterns yet</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>

      <!-- Projects -->
      <div class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all" flat>
          <q-card-section class="q-pb-none">
            <div class="text-subtitle2 text-weight-bold text-accent q-mb-xs">
              <q-icon name="folder" size="18px" class="q-mr-xs" /> Projects
            </div>
          </q-card-section>
          <q-list dense separator class="recent-list">
            <q-item v-for="proj in recentProjects" :key="'rproj-' + proj.id" class="recent-item clickable" v-ripple @click="navigateTo('/projects')">
              <q-item-section avatar class="q-py-xs">
                <q-avatar rounded size="40px" class="thumbnail-avatar">
                  <q-img v-if="proj.fotoPaths && proj.fotoPaths.length > 0" :src="convertFileSrc(proj.fotoPaths[0]!)" class="thumbnail-img" fit="cover" />
                  <q-icon v-else name="folder_open" size="24px" color="grey-4" />
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label class="text-weight-medium">{{ proj.name || 'Unnamed' }}</q-item-label>
                <q-item-label caption>{{ proj.totalCosts != null ? `${proj.totalCosts.toFixed(2)} €` : '—' }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item v-if="recentProjects.length === 0" class="text-grey-5 justify-center">
              <q-item-section class="text-center">No projects yet</q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>
    </div>
    <!-- Low Stock Fabrics -->
    <q-card class="glass border-radius-all q-mb-lg" flat>
      <q-card-section>
        <div class="text-subtitle1 text-weight-bold text-warning q-mb-sm">
          <q-icon name="warning" size="20px" class="q-mr-xs" /> Low Stock Fabrics
          <q-badge color="warning" class="q-ml-sm" text-color="dark">{{ lowStockFabrics.length }}</q-badge>
        </div>
      </q-card-section>
      <q-card-section class="q-pt-none" v-if="lowStockFabrics.length > 0">
        <q-list dense separator>
          <q-item v-for="fab in lowStockFabrics" :key="'ls-' + fab.id" class="low-stock-item clickable" v-ripple @click="navigateTo('/fabrics')">
            <q-item-section avatar>
              <q-avatar rounded size="40px" class="thumbnail-avatar">
                <q-img v-if="fab.fotoPath" :src="convertFileSrc(fab.fotoPath)" class="thumbnail-img" fit="cover" />
                <q-icon v-else name="image" size="24px" color="grey-4" />
              </q-avatar>
            </q-item-section>
            <q-item-section>
              <q-item-label class="text-weight-medium">
                <!-- Warn-Icon als visuelle Hervorhebung des knappen Bestands -->
                <q-icon name="warning" size="16px" color="orange" class="q-mr-xs" />
                {{ fab.name || 'Unnamed' }}
              </q-item-label>
              <q-item-label caption>{{ fab.producer || '—' }}</q-item-label>
            </q-item-section>
            <q-item-section side>
              <div class="column items-end">
                <span class="text-caption text-grey-6">Used: {{ formatMeters(fab.usedLength) }}</span>
                <span class="text-weight-bold text-negative">{{ formatMeters(fab.remainingLength) }} left</span>
              </div>
            </q-item-section>
          </q-item>
        </q-list>
      </q-card-section>
      <q-card-section class="q-pt-none text-center text-grey-5" v-else>
        <q-icon name="check_circle" size="32px" color="positive" />
        <p class="q-mt-xs">All fabrics are well stocked!</p>
      </q-card-section>
    </q-card>

    <!-- Active Projects -->
    <h6 class="section-title text-grey-8 q-mt-lg q-mb-sm">Active Projects</h6>
    <div class="row q-col-gutter-md q-mb-lg">
      <div v-for="proj in activeProjects" :key="'ap-' + proj.id" class="col-xs-12 col-md-4">
        <q-card class="glass border-radius-all project-card clickable" flat v-ripple @click="navigateTo('/projects')">
          <q-img v-if="proj.fotoPaths && proj.fotoPaths.length > 0" :src="convertFileSrc(proj.fotoPaths[0]!)" class="project-card-image border-radius-top" fit="cover" height="140px">
            <div class="absolute-bottom text-subtitle2 text-weight-bold">{{ proj.name }}</div>
          </q-img>
          <q-card-section v-else class="project-card-noimage border-radius-top column items-center justify-center">
            <q-icon name="folder_open" size="48px" color="grey-3" />
            <div class="text-subtitle2 text-weight-bold q-mt-sm text-grey-7">{{ proj.name }}</div>
          </q-card-section>
          <q-card-section class="q-py-sm row justify-between items-center">
            <span class="text-caption text-grey-7">Size: {{ proj.size ?? '—' }}</span>
            <span class="text-weight-bold text-primary">{{ proj.totalCosts != null ? `${proj.totalCosts.toFixed(2)} €` : '—' }}</span>
          </q-card-section>
        </q-card>
      </div>
      <div v-if="activeProjects.length === 0" class="col-12 text-center text-grey-5 q-py-lg">
        <q-icon name="construction" size="40px" color="grey-4" />
        <p class="q-mt-sm">No active projects yet.</p>
      </div>
    </div>
    <!-- Quick Action FABs -->
    <q-page-sticky position="bottom-right" :offset="[18, 100]">
      <div class="column q-gutter-sm items-end">
        <q-btn class="glass-btn fab-glass" fab icon="inventory_2" color="primary" @click="openAddFabricDialog">
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">Add Fabric</q-tooltip>
        </q-btn>
        <q-btn class="glass-btn fab-glass" fab icon="content_paste" color="secondary" @click="openAddPatternDialog">
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">Add Pattern</q-tooltip>
        </q-btn>
        <q-btn class="glass-btn fab-glass" fab icon="folder" color="accent" @click="openAddProjectDialog">
          <q-tooltip anchor="top middle" self="bottom middle" :offset="[0, -8]">Add Project</q-tooltip>
        </q-btn>
      </div>
    </q-page-sticky>

    <!-- Add-Dialoge -->
    <q-dialog v-model="showAddFabricDialog">
      <GenericInputs v-model="newFabric" :schema="fabricSchema" @save="saveFabric" @cancel="cancelAddFabric" title="New Fabric" />
    </q-dialog>
    <q-dialog v-model="showAddPatternDialog">
      <GenericInputs v-model="newPattern" :schema="patternSchema" @save="savePattern" @cancel="cancelAddPattern" title="New Pattern" />
    </q-dialog>
    <q-dialog v-model="showAddProjectDialog">
      <GenericInputs v-model="newProject" :schema="projectSchema" @save="saveProject" @cancel="cancelAddProject" title="New Project" />
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
/**
 * DashboardPage — zentrale Übersichtsseite der Iron-Thread-Anwendung.
 *
 * Lädt beim Mounten alle Daten aus den Pinia-Stores und stellt sie
 * in übersichtlichen Dashboard-Komponenten dar.
 * Alle relevanten Elemente sind klickbar und navigieren per Vue-Router
 * zur entsprechenden Detailseite.
 */

import { onBeforeMount, ref, computed } from 'vue';
import { useRouter } from 'vue-router';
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
import { computeFabricStockUsage, isFabricLowStock } from 'src/utils/fabricStock';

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
import { toBase64 } from 'src/utils';

// Router-Instanz für Navigation
const router = useRouter();

/**
 * Navigiert zur angegebenen Route.
 * Wird von allen klickbaren Dashboard-Elementen verwendet.
 *
 * @param path - Der Zielpfad (z. B. '/fabrics', '/patterns', '/projects')
 */
const navigateTo = (path: string): void => {
  router.push(path);
};

// Store-Instanzen
const fabricStore = useFabricStore();
const fabricXProjectStore = useFabricXProject();
const patternStore = usePatternStore();
const projectStore = useProjectStore();

// Daten beim Mounten laden (inkl. Verbrauchsdaten für die Low-Stock-Bewertung)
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

/**
 * Ein Eintrag im Low-Stock-Widget: Ein Stoff erweitert um die berechneten
 * Bestandskennzahlen (verbrauchte und verbleibende Länge in Metern).
 */
type LowStockFabric = Fabric & {
  /** Über alle Projekte verbrauchte Länge in Metern. */
  usedLength: number;
  /** Verbleibende Länge in Metern (Gesamtlänge − Verbrauch, nie negativ). */
  remainingLength: number;
};

/**
 * Low Stock Fabrics: Alle Stoffe, deren **Restbestand** knapp wird.
 *
 * Die Bewertung basiert – anders als früher – nicht auf der absoluten
 * Gesamtlänge, sondern auf der verbleibenden Länge nach Abzug des Verbrauchs
 * (`fabricLength` aus `fabric_x_project`). Die Schwellwerte sind zentral in
 * `src/utils/fabricStock.ts` definiert und identisch zu `FabricCard.vue`.
 * Die Liste wird nach dem kritischsten Restbestand (aufsteigend) sortiert.
 */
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

/**
 * Formatiert eine Meterangabe einheitlich mit einer Nachkommastelle.
 *
 * @param meters - Länge in Metern.
 * @returns Formatierter String, z. B. `"3.5 m"`.
 */
const formatMeters = (meters: number): string => `${meters.toFixed(1)} m`;

const recentFabrics = computed<Fabric[]>(() =>
  [...fabricStore.fabrics].sort((a, b) => b.id - a.id).slice(0, 5),
);
const recentPatterns = computed<Pattern[]>(() =>
  [...patternStore.patterns].sort((a, b) => b.id - a.id).slice(0, 5),
);
const recentProjects = computed<Project[]>(() =>
  [...projectStore.projects].sort((a, b) => b.id - a.id).slice(0, 5),
);

// Active Projects (3 neueste)
const activeProjects = computed<Project[]>(() =>
  [...projectStore.projects].sort((a, b) => b.id - a.id).slice(0, 3),
);

// Dialog-Controls
const showAddFabricDialog = ref(false);
const showAddPatternDialog = ref(false);
const showAddProjectDialog = ref(false);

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

/**
 * Speichert einen neuen Fabric-Eintrag.
 * Konvertiert ein optionales Foto in Base64 und weist es `fabric.fileData` zu.
 *
 * @param fabric - Der zu speichernde Fabric-Eintrag
 * @param file - Optionales Foto-File zum Base64-Kodieren
 * @see {@link fabricSave} für den tatsächlichen Speichervorgang
 */
const saveFabric = async (fabric: Fabric, file: File | undefined = undefined) => {
  if (file) {
    const fileData = await toBase64(file);
    fabric.fileData = fileData.split(',')[1] as string;
  }
  await fabricSave(fabric, showAddFabricDialog);
};

/**
 * Speichert einen neuen Pattern-Eintrag.
 * PDF-Dateien werden direkt per `savePdfToDisk` auf der Festplatte gespeichert,
 * um den Base64-Memory-Overhead zu vermeiden. Danach wird `fileData` gelöscht,
 * da Patterns keine Base64-Bilddaten benötigen.
 *
 * @param pattern - Der zu speichernde Pattern-Eintrag
 * @param file - Optionales PDF-File zum Speichern auf Disk
 * @see {@link savePdfToDisk} für das platzsparende PDF-Handling
 * @see {@link patternSave} für den tatsächlichen Speichervorgang
 */
const savePattern = async (pattern: Pattern, file: File | undefined = undefined) => {
  const { savePdfToDisk: savePatternPdf } = await import('src/utils');
  if (file) {
    pattern.filePath = await savePatternPdf(file);
  }
  delete (pattern as Record<string, unknown>).fileData;
  await patternSave(pattern, showAddPatternDialog);
};

/**
 * Speichert einen neuen Project-Eintrag.
 * Konvertiert ein optionales Foto in Base64 und speichert es als Array
 * in `project.fileData`, da das Typ-Feld `string[]` (Mehrfach-Foto-Unterstützung) erwartet.
 *
 * @param project - Der zu speichernde Project-Eintrag
 * @param file - Optionales Foto-File zum Base64-Kodieren
 * @see {@link projectSave} für den tatsächlichen Speichervorgang
 * @see {@link Project.fileData} in `src/types/extendenProject.ts`
 */
const saveProject = async (project: Project, file: File | undefined = undefined) => {
  if (file) {
    const fullBase64 = await toBase64(file);
    /**
     * Base64-String in ein Array wrappen, da `Project.fileData`
     * als `string[]` (Mehrfach-Foto-Unterstützung) deklariert ist.
     * Ein einzelnes Foto wird als Eintrag im Array abgelegt.
     *
     * @see {@link Project.fileData} in `src/types/extendenProject.ts`
     */
    // Non-null assertion (!) da das Split-Ergebnis garantiert existiert
    // (toBase64 liefert eine gültige data:-URL)
    project.fileData = [fullBase64.split(',')[1]!];
  }
  await projectSave(project, file, showAddProjectDialog);
};

const cancelAddFabric = () => fabricCancel(undefined, showAddFabricDialog);
const cancelAddPattern = () => patternCancel(undefined, showAddPatternDialog);
const cancelAddProject = () => projectCancel(undefined, showAddProjectDialog);
</script>

<style lang="scss" scoped>
/**
 * DashboardPage – Spezifische Styles.
 * Glas-Effekte sind in src/css/app.scss definiert.
 */

/**
 * Klickbare Elemente erhalten einen Pointer-Cursor,
 * um die Interaktivität visuell zu signalisieren.
 */
.clickable {
  cursor: pointer;
}

.stat-card {
  transition: transform 0.25s cubic-bezier(0.25, 0.8, 0.25, 1);
  &:hover { transform: translateY(-3px); }
}
.stat-number {
  font-size: 2rem;
  font-weight: 700;
  line-height: 1.1;
  color: rgba(40, 40, 40, 0.92);
}
.stat-label {
  font-size: 0.85rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: rgba(40, 40, 40, 0.55);
}
.section-title {
  font-weight: 600;
  letter-spacing: 0.03em;
  border-bottom: 1px solid rgba(255, 255, 255, 0.3);
  padding-bottom: 4px;
}
.recent-list .recent-item,
.low-stock-item {
  border-radius: 8px;
  margin: 2px 4px;
  transition: background 0.2s ease;
  &:hover { background: rgba(255, 255, 255, 0.25); }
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
  transition: transform 0.25s cubic-bezier(0.25, 0.8, 0.25, 1);
  &:hover { transform: translateY(-3px); }
}
.project-card-image { border-radius: 0.75rem 0.75rem 0 0; }
.project-card-noimage {
  height: 140px;
  background: rgba(255, 255, 255, 0.15);
}
.q-page-sticky .column { pointer-events: auto; }
</style>
