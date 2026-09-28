<!--
KindOfFabricPage.vue - Page for managing KindOfFabric entries.

Displays all kind-of-fabric entries in a list and provides a
floating action button for adding new entries via a dialog.
-->
<template>
  <q-page class="column">
    <KindOfFabricsList />

    <!-- Floating action button for adding a new kind of fabric -->
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-btn fab-glass glass-text"
        fab
        icon="add"
        @click="showAddDialog = !showAddDialog"
      />
    </q-page-sticky>
  </q-page>
</template>

<script setup lang="ts">
/**
 * @file KindOfFabricPage.vue
 *
 * Page component for managing KindOfFabric entries.
 * Uses KindOfFabricsList to display entries and a FAB to trigger the add dialog.
 */

import KindOfFabricsList from 'src/components/kindOfFabric/KindOfFabricsList.vue';
import { ref } from 'vue';

/** Controls the visibility of the add-new-kind-of-fabric dialog. */
const showAddDialog = ref(false);
</script>