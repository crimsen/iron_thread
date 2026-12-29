import { onBeforeUnmount, reactive, ref, watch } from 'vue';
import { applySettings, settingsState, useSettingsStore } from 'src/stores/settingsStore';
import type { ListFilterKey } from 'src/stores/settingsStore';
import { saveSettings } from 'src/utils/settings';

export function useListFilters(scope: ListFilterKey) {
  const settings = useSettingsStore();
  const remembered = settings.rememberFilters ? settings.listFilters[scope] : undefined;
  const search = ref(remembered?.search ?? '');
  const onlyUnfiled = ref(remembered?.onlyUnfiled ?? false);
  // The lists keep this filter root-only; a selected folder takes precedence.
  const categories = reactive<Record<string, string[]>>({ ...remembered?.categories });

  const persist = () => {
    if (!settings.rememberFilters) return;
    applySettings({
      listFilters: {
        ...settings.listFilters,
        [scope]: {
          search: search.value,
          onlyUnfiled: onlyUnfiled.value,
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
    onlyUnfiled.value = false;
    for (const axis of Object.keys(categories)) delete categories[axis];
  };

  watch([search, onlyUnfiled, categories], persist, { deep: true });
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

  return { search, onlyUnfiled, categories };
}
