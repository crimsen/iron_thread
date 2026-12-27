/**
 * Tests für das Settings-Boot-File (src/boot/settings.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';

const { applyOrientation, applySystemBarIcons, loadSettings } = vi.hoisted(() => ({
  applyOrientation: vi.fn().mockResolvedValue(undefined),
  applySystemBarIcons: vi.fn().mockResolvedValue(undefined),
  loadSettings: vi.fn(),
}));

vi.mock('src/utils/orientation', () => ({ applyOrientation }));
vi.mock('src/utils/systemBars', () => ({ applySystemBarIcons }));
vi.mock('src/utils/settings', () => ({ loadSettings }));

import boot from 'src/boot/settings';
import { applySettings, DEFAULT_SETTINGS } from 'src/stores/settingsStore';

describe('settings boot', () => {
  beforeEach(() => {
    applySettings({ ...DEFAULT_SETTINGS });
    loadSettings.mockReset().mockResolvedValue({ orientation: 'landscape' });
    applyOrientation.mockReset().mockResolvedValue(undefined);
    applySystemBarIcons.mockReset().mockResolvedValue(undefined);
  });

  it('wendet die gespeicherte Ausrichtung beim Start an', async () => {
    const app = { config: { globalProperties: { $q: { dark: { set: vi.fn() } } } } };

    await boot({ app } as never);

    expect(applyOrientation).toHaveBeenCalledWith('landscape');
  });
});
