<template>
  <q-layout view="lHh Lpr lFf">
    <q-header elevated class="glass border-radius-all q-ma-md">
      <q-toolbar>
        <q-btn flat dense round icon="menu" aria-label="Menu" @click="toggleLeftDrawer" />
      </q-toolbar>
    </q-header>

    <q-drawer class="glass-drawer" v-model="leftDrawerOpen" :width="200">
      <q-list>
        <q-item-label header class="text-weight-bold text-uppercase text-grey-8 q-mt-md">Navigation</q-item-label>
        <q-item clickable v-ripple :to="{ name: 'dashboard' }" exact>
          <q-item-section avatar>
            <q-icon name="dashboard" />
          </q-item-section>
          <q-item-section>Dashboard</q-item-section>
        </q-item>
        <q-item clickable v-ripple :to="{ name: 'fabrics' }" exact>
          <q-item-section avatar>
            <q-icon name="inventory_2" />
          </q-item-section>
          <q-item-section>Fabrics</q-item-section>
        </q-item>
        <q-item clickable v-ripple :to="{ name: 'patterns' }" exact>
          <q-item-section avatar>
            <q-icon name="content_paste" />
          </q-item-section>
          <q-item-section>Patterns</q-item-section>
        </q-item>
        <q-item clickable v-ripple :to="{ name: 'projects' }" exact>
          <q-item-section avatar>
            <q-icon name="folder" />
          </q-item-section>
          <q-item-section>Projects</q-item-section>
        </q-item>
        <!--
          Navigationslink zur Stoffarten-Verwaltung (Kind of Fabrics).
          Verwendet das Icon 'category' und zeigt den Eintrag "Kind of Fabrics" an.
        -->
        <q-item clickable v-ripple :to="{ name: 'kindOfFabrics' }" exact>
          <q-item-section avatar>
            <q-icon name="category" />
          </q-item-section>
          <q-item-section>Kind of Fabrics</q-item-section>
        </q-item>
      </q-list>
    </q-drawer>

    <q-page-container>
      <router-view />
    </q-page-container>
  </q-layout>
</template>

<script setup lang="ts">
/**
 * @file MainLayout.vue
 *
 * Haupt-Layout-Komponente der Anwendung.
 * Enthält:
 * - Eine Kopfzeile (q-header) mit einem Menü-Button zum Umschalten der Seitenleiste
 * - Eine Seitenleiste (q-drawer) mit der Hauptnavigation
 * - Den Inhaltsbereich (q-page-container) mit dem Router-View
 *
 * Die Navigationseinträge verlinken auf die benannten Routes aus `src/router/routes.ts`.
 * Das Layout verwendet Quasar-Komponenten und das 'glass'-Designsystem.
 */
import { ref } from 'vue';

/** Steuert die Sichtbarkeit der linken Seitenleiste (Drawer). */
const leftDrawerOpen = ref(false);

/**
 * Schaltet den linken Drawer um.
 * Wird vom Menü-Button in der Kopfzeile aufgeruf.*/
function toggleLeftDrawer() {
  leftDrawerOpen.value = !leftDrawerOpen.value;
}
</script>
