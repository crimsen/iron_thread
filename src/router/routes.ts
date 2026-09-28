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
        path: 'projects',
        name: 'projects',
        component: () => import('pages/ProjectPage.vue'),
      },
      {
        path: 'kind-of-fabrics',
        name: 'kindOfFabrics',
        component: () => import('pages/KindOfFabricPage.vue'),
      },
    ],
  },

  // Always leave this as last one,
  // but you can also remove it
  {
    path: '/:catchAll(.*)*',
    component: () => import('pages/ErrorNotFound.vue'),
  },
];

export default routes;
