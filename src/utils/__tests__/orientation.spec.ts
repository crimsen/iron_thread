/**
 * Tests für die Ausrichtungs-Hilfe (src/utils/orientation.ts).
 *
 * Deckt die Laufzeit-Erkennung ab (nur native iOS/Android-App) und dass der
 * Plugin-Befehl außerhalb davon gar nicht erst aufgerufen wird.
 *
 * @vitest-environment happy-dom
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke, isTauri: vi.fn() }));
vi.mock('quasar', () => ({ Platform: { is: { ios: false, android: false } } }));

import { isTauri } from '@tauri-apps/api/core';
import { Platform } from 'quasar';
import { applyOrientation, supportsOrientation } from 'src/utils/orientation';

/** Set the runtime the capability check reads from. */
const setRuntime = (tauri: boolean, ios: boolean, android: boolean) => {
  vi.mocked(isTauri).mockReturnValue(tauri);
  Platform.is.ios = ios;
  Platform.is.android = android;
};

describe('orientation util', () => {
  beforeEach(() => {
    invoke.mockReset().mockResolvedValue(undefined);
    setRuntime(false, false, false);
  });

  it('is supported only in the native iOS/Android app', () => {
    setRuntime(true, true, false);
    expect(supportsOrientation()).toBe(true);
    setRuntime(true, false, true);
    expect(supportsOrientation()).toBe(true);
    setRuntime(false, true, false); // mobile browser
    expect(supportsOrientation()).toBe(false);
    setRuntime(true, false, false); // desktop Tauri
    expect(supportsOrientation()).toBe(false);
  });

  it('does not invoke the plugin outside the native mobile app', async () => {
    await applyOrientation('landscape');
    expect(invoke).not.toHaveBeenCalled();
  });

  it('invokes the plugin in the native mobile app', async () => {
    setRuntime(true, true, false);
    await applyOrientation('landscape');
    expect(invoke).toHaveBeenCalledWith('plugin:orientation|set_orientation', {
      mode: 'landscape',
    });
  });
});
