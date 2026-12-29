import { reactive } from 'vue';

/** App theme preference. */
export type ThemeMode = 'light' | 'dark' | 'system';
/** Length dimension unit. */
export type LengthUnit = 'm' | 'cm' | 'in';
/** Currency code. */
export type Currency = 'EUR' | 'USD' | 'GBP' | 'CHF';
/**
 * How large photos are stored on disk. Reduced levels are downscaled once on save,
 * which makes saving much faster and uses less space.
 */
export type PhotoQuality = 'original' | 'high' | 'medium' | 'low';
/** Screen orientation preference. */
export type Orientation = 'auto' | 'portrait' | 'landscape';
/** List display mode: card grid or compact list. */
export type ViewMode = 'grid' | 'list';
export type ListFilterKey = 'fabric' | 'pattern' | 'project' | 'person';
export type RememberedListFilters = {
  search: string;
  onlyUnfiled: boolean;
  categories?: Record<string, string[]>;
};

/** Downscale presets for {@link PhotoQuality} (max edge length in px, JPEG quality). */
export const PHOTO_QUALITY_PRESETS: Record<
  Exclude<PhotoQuality, 'original'>,
  { maxDimension: number; quality: number }
> = {
  high: { maxDimension: 2560, quality: 90 },
  medium: { maxDimension: 1600, quality: 80 },
  low: { maxDimension: 1024, quality: 70 },
};

export interface AppSettings {
  theme: ThemeMode;
  locale: 'de' | 'en-US';
  lengthUnit: LengthUnit;
  widthUnit: LengthUnit;
  currency: Currency;
  /** Stored photo size: `original` keeps the full resolution. */
  photoQuality: PhotoQuality;
  /** Automatically delete hidden fabrics that are no longer used by any project. */
  autoDeleteUnusedFabrics: boolean;
  /** Screen orientation; only affects mobile (no-op on desktop/web). */
  orientation: Orientation;
  /** Display mode of the fabric list. */
  fabricView: ViewMode;
  /** Display mode of the pattern list. */
  patternView: ViewMode;
  /** Display mode of the project list. */
  projectView: ViewMode;
  foldersEnabled: boolean;
  rememberFilters: boolean;
  listFilters: Partial<Record<ListFilterKey, RememberedListFilters>>;
}

/** Defaults used when no settings were saved yet. */
export const DEFAULT_SETTINGS: AppSettings = {
  theme: 'system',
  locale: 'de',
  lengthUnit: 'm',
  widthUnit: 'm',
  currency: 'EUR',
  photoQuality: 'original',
  autoDeleteUnusedFabrics: true,
  orientation: 'portrait',
  fabricView: 'grid',
  patternView: 'grid',
  projectView: 'grid',
  foldersEnabled: false,
  rememberFilters: false,
  listFilters: {},
};

/**
 * Global, reactive app settings (theme, language, units, currency, photo quality).
 *
 * Deliberately a plain reactive singleton (not a Pinia store) so it is available
 * everywhere — including boot files and tests — without an active Pinia instance.
 * Persisting (Tauri store) and applying (`$q.dark`, i18n locale) happen in
 * `src/boot/settings.ts` and on the settings page.
 */
export const settingsState = reactive<AppSettings>({ ...DEFAULT_SETTINGS });

/** Access the settings (drop-in for the former Pinia store getter). */
export const useSettingsStore = (): AppSettings => settingsState;

/** Merge a partial update into the settings. */
export const applySettings = (patch: Partial<AppSettings>): void => {
  Object.assign(settingsState, patch);
};
