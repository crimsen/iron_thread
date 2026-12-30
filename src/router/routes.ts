/**
 * @file routes.ts
 *
 * Definiert alle Vue-Router-Routen der Anwendung.
 *
 * Aufbau:
 * - Stamm-Route (`/`) mit `MainLayout` als Container
 *   - `dashboard`: Startseite
 *   - `fabrics`: Stoff-Verwaltung
 *   - `patterns`: Schnittmuster-Verwaltung
 *   - `projects`: Projekt-Verwaltung
 *   - `kindOfFabrics`: Stoffarten-Verwaltung
 * - Catch-All-Route (`/:catchAll(.*)*`) für 404-Fehler – **muss immer die letzte sein**
 */

import type { RouteRecordRaw } from 'vue-router';

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    component: () => import('layouts/MainLayout.vue'),
    children: [
      { path: '', component: () => import('pages/DashboardPage.vue'), name: 'dashboard' },
      { path: 'fabrics', component: () => import('pages/FabricPage.vue'), name: 'fabrics' },
      {
        path: 'patterns',
        name: 'patterns',
        component: () => import('pages/PatternPage.vue'),
      },
      {
        path: 'knowledge',
        name: 'knowledge',
        component: () => import('pages/KnowledgePage.vue'),
      },
      {
        path: 'projects',
        name: 'projects',
        component: () => import('pages/ProjectPage.vue'),
      },
      {
        path: 'persons',
        name: 'persons',
        component: () => import('pages/PersonPage.vue'),
      },
      /**
       * Route zur Verwaltung der Stoffarten (Kind of Fabrics).
       * Erreichbar unter `/kind-of-fabrics` mit dem Routen-Namen `kindOfFabrics`.
       */
      {
        path: 'kind-of-fabrics',
        name: 'kindOfFabrics',
        component: () => import('pages/KindOfFabricPage.vue'),
      },
      {
        path: 'settings',
        name: 'settings',
        component: () => import('pages/SettingsPage.vue'),
      },
      {
        path: 'about',
        name: 'about',
        component: () => import('pages/AboutPage.vue'),
      },
      {
        path: 'licenses',
        name: 'licenses',
        component: () => import('pages/LicensesPage.vue'),
      },
    ],
  },

  /**
   * Catch-All-Route – immer als letzte Route definieren.
   * Zeigt eine 404-Fehlerseite für nicht existierende Pfade an.
   * Kann bei Bedarf entfernt werden.
   */
  {
    path: '/:catchAll(.*)*',
    component: () => import('pages/ErrorNotFound.vue'),
  },
];

export default routes;
