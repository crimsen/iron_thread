<!--
KindOfFabricPage.vue - Page for managing KindOfFabric entries.

Displays all kind-of-fabric entries in a list and provides a
floating action button for adding new entries via a dialog.
-->
<template>
  <q-page class="column page-content">
    <KindOfFabricsList ref="listRef" />

    <!-- Floating action button for adding a new kind of fabric -->
    <q-page-sticky position="bottom-right" :offset="[18, 18]">
      <q-btn
        class="glass-bg-primary fab-glass"
        fab
        icon="add"
        :aria-label="t('kindOfFabrics.new')"
        @click="listRef?.openAddDialog()"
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
import { useI18n } from 'vue-i18n';

const { t } = useI18n();

/** The list component; the create dialog lives there (opened by the FAB). */
const listRef = ref<InstanceType<typeof KindOfFabricsList> | null>(null);
</script>
