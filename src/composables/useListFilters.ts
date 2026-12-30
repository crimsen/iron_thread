import { onBeforeUnmount, reactive, ref, watch } from 'vue';
import { applySettings, settingsState, useSettingsStore } from 'src/stores/settingsStore';
import type { ListFilterKey } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';

export function useListFilters(scope: ListFilterKey) {
  const settings = useSettingsStore();
  const remembered = settings.rememberFilters ? settings.listFilters[scope] : undefined;
  const search = ref(remembered?.search ?? '');
  // Category filters only narrow the current folder; they are not folder-scoped.
  const categories = reactive<Record<string, string[]>>({ ...remembered?.categories });

  const persist = () => {
    if (!settings.rememberFilters) return;
    applySettings({
      listFilters: {
        ...settings.listFilters,
        [scope]: {
          search: search.value,
          categories: Object.fromEntries(
            Object.entries(categories).filter(([, values]) => values.length > 0),
          ),
        },
      },
    });
    void saveSettings({ ...settingsState });
  };
  const reset = () => {
    search.value = '';
    for (const axis of Object.keys(categories)) delete categories[axis];
  };

  watch([search, categories], persist, { deep: true });
  watch(
    () => settings.rememberFilters,
    (enabled) => {
      if (enabled) persist();
      else {
        reset();
        const { [scope]: _discarded, ...listFilters } = settings.listFilters;
        applySettings({ listFilters });
        void saveSettings({ ...settingsState });
      }
    },
  );
  onBeforeUnmount(() => {
    if (!settings.rememberFilters) reset();
  });

  return { search, categories };
}
