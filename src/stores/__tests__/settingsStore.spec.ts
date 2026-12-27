/**
 * Tests für die App-Einstellungen (settingsStore als reaktives Singleton).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach } from 'vitest';
import {
  DEFAULT_SETTINGS,
  applySettings,
  settingsState,
  useSettingsStore,
} from 'src/stores/settingsStore';

describe('settingsStore', () => {
  beforeEach(() => {
    applySettings({ ...DEFAULT_SETTINGS });
  });

  it('startet mit den Standardwerten', () => {
    expect(DEFAULT_SETTINGS.theme).toBe('system');
    expect(DEFAULT_SETTINGS.locale).toBe('de');
    expect(DEFAULT_SETTINGS.lengthUnit).toBe('m');
    expect(DEFAULT_SETTINGS.currency).toBe('EUR');
    expect(DEFAULT_SETTINGS.photoQuality).toBe('original');
    expect(DEFAULT_SETTINGS.orientation).toBe('portrait');
    expect(DEFAULT_SETTINGS.fabricView).toBe('grid');
    expect(DEFAULT_SETTINGS.patternView).toBe('grid');
    expect(DEFAULT_SETTINGS.projectView).toBe('grid');
  });

  it('useSettingsStore liefert denselben reaktiven Zustand', () => {
    expect(useSettingsStore()).toBe(settingsState);
  });

  it('applySettings merged Teiländerungen', () => {
    applySettings({ theme: 'dark', currency: 'USD' });
    expect(settingsState.theme).toBe('dark');
    expect(settingsState.currency).toBe('USD');
    // Nicht übergebene Felder bleiben unverändert.
    expect(settingsState.lengthUnit).toBe('m');
  });
});
