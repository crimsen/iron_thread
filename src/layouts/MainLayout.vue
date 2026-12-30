<template>
  <q-layout view="hHh Lpr lFf">
    <q-header class="glass">
      <q-toolbar>
        <q-btn
          v-if="$q.screen.lt.md"
          flat
          dense
          round
          icon="menu"
          :aria-label="t('app.menu')"
          @click="toggleLeftDrawer"
        />
        <q-toolbar-title class="text-weight-bold text-body1 q-ml-sm">
          {{ t('app.name') }}
        </q-toolbar-title>
      </q-toolbar>
    </q-header>

    <q-drawer class="glass-drawer" v-model="leftDrawerOpen" :width="220" show-if-above>
      <q-list>
        <q-item-label header class="text-weight-bold text-uppercase text-grey-8 q-mt-md">
          {{ t('app.name') }}
        </q-item-label>
        <q-item
          v-for="link in navLinks"
          :key="link.name"
          clickable
          v-ripple
          :to="{ name: link.name }"
          exact
        >
          <q-item-section avatar>
            <q-icon :name="link.icon" />
          </q-item-section>
          <q-item-section>{{ t(link.label) }}</q-item-section>
        </q-item>
      </q-list>
    </q-drawer>

    <q-page-container>
      <router-view />
    </q-page-container>

    <!-- Global choice dialog for PDFs handed over by the OS -->
    <OpenedPdfDialog />
    <PairingDeepLinkHandler />
    <SyncDataRefresh />
  </q-layout>
</template>

<script setup lang="ts">
/**
 * @file MainLayout.vue
 *
 * Haupt-Layout der Anwendung: Kopfzeile mit Titel, eine Navigations-Seitenleiste
 * und der Inhaltsbereich (router-view). Theme- und Sprachwahl liegen auf der
 * Einstellungsseite.
 *
 * Alle sichtbaren Texte laufen über vue-i18n (Standard: Deutsch).
 */
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Notify, useQuasar } from 'quasar';
import { useRouter } from 'vue-router';
import { isTauri } from '@tauri-apps/api/core';
import OpenedPdfDialog from 'src/components/patterns/OpenedPdfDialog.vue';
import PairingDeepLinkHandler from 'src/components/sync/PairingDeepLinkHandler.vue';
import SyncDataRefresh from 'src/components/sync/SyncDataRefresh.vue';
import { checkForUpdate, isUpdaterSupported } from 'src/utils/updater';
import { checkUpdateHint } from 'src/api/update';

const $q = useQuasar();
const router = useRouter();

/** Steuert die Sichtbarkeit der linken Seitenleiste (Drawer). */
const leftDrawerOpen = ref(false);

const { t } = useI18n();

function toggleLeftDrawer() {
  leftDrawerOpen.value = !leftDrawerOpen.value;
}

/**
 * Nach dem Start einmal still nach einer neuen Version suchen.
 *
 * Windows-Desktop hat den echten, signatur-geprüften In-App-Updater: dort wird
 * nur ein Hinweis gezeigt – die Installation erfordert immer eine ausdrückliche
 * Bestätigung auf der Einstellungsseite. Auf allen anderen Plattformen
 * (Linux/macOS, Android, iOS) gibt es nur einen Hinweis mit Link, kein Download
 * und keine Installation.
 */
onMounted(async () => {
  if (isUpdaterSupported()) {
    try {
      const update = await checkForUpdate();
      if (!update) return;
      Notify.create({
        type: 'info',
        message: t('settings.updates.available', { version: update.version }),
        actions: [
          {
            label: t('settings.updates.notifyAction'),
            color: 'white',
            handler: () => void router.push({ name: 'settings' }),
          },
        ],
      });
    } catch (e) {
      console.warn('startup update check failed', e);
    }
    return;
  }

  // Every other native build (Linux/macOS desktop, Android, iOS) — a plain hint.
  // `isTauri()` alone covers mobile too (unlike `isNativeDesktop()`).
  if (!isTauri()) return;
  try {
    const hint = await checkUpdateHint();
    if (!hint) return;
    Notify.create({
      type: 'info',
      message: t('settings.updates.available', { version: hint.version }),
      actions: [
        {
          label: t('settings.updates.notifyAction'),
          color: 'white',
          handler: () => void router.push({ name: 'settings' }),
        },
      ],
    });
  } catch (e) {
    console.warn('startup update hint failed', e);
  }
});

/** Navigationseinträge (Route-Name + Icon + i18n-Key). */
const navLinks = [
  { name: 'dashboard', icon: 'dashboard', label: 'nav.dashboard' },
  { name: 'fabrics', icon: 'inventory_2', label: 'nav.fabrics' },
  { name: 'patterns', icon: 'content_paste', label: 'nav.patterns' },
  { name: 'knowledge', icon: 'menu_book', label: 'nav.knowledge' },
  { name: 'projects', icon: 'folder', label: 'nav.projects' },
  { name: 'persons', icon: 'person', label: 'nav.persons' },
  { name: 'kindOfFabrics', icon: 'category', label: 'nav.kindOfFabrics' },
  { name: 'settings', icon: 'settings', label: 'nav.settings' },
  { name: 'about', icon: 'info', label: 'nav.about' },
] as const;
</script>
