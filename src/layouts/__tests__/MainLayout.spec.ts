/**
 * Tests für das MainLayout.
 *
 * Prüft, ob Kopfzeile, Navigation und Theme-/Sprachumschalter gerendert werden
 * und die Navigationseinträge vorhanden sind.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import MainLayout from 'src/layouts/MainLayout.vue';

vi.mock('src/api/sync', () => ({
  onPairingCompleted: vi.fn().mockResolvedValue(vi.fn()),
  takePendingPairing: vi.fn().mockResolvedValue(null),
  onPairingDeeplink: vi.fn().mockResolvedValue(vi.fn()),
  onDataChanged: vi.fn().mockResolvedValue(vi.fn()),
  acceptPairing: vi.fn(),
}));

const { notify, checkForUpdate, isUpdaterSupported, checkUpdateHint, isTauri } = vi.hoisted(() => ({
  notify: vi.fn(),
  checkForUpdate: vi.fn(),
  // Off by default so the layout tests below stay platform-neutral.
  isUpdaterSupported: vi.fn(() => false),
  checkUpdateHint: vi.fn(),
  // Default: the browser/dev build is not Tauri, so the hint path stays off.
  isTauri: vi.fn(() => false),
}));

// useQuasar wird nicht über den echten Quasar-Plugin benötigt.
vi.mock('quasar', () => ({
  useQuasar: () => ({
    dark: { isActive: false, toggle: vi.fn() },
    screen: { lt: { md: true } },
  }),
  Notify: { create: notify },
}));

vi.mock('@tauri-apps/api/core', () => ({ isTauri }));

// The startup update check must not touch the real plugin in tests.
vi.mock('src/utils/updater', () => ({ isUpdaterSupported, checkForUpdate }));
// The non-Windows hint check must not hit the real invoke in tests.
vi.mock('src/api/update', () => ({ checkUpdateHint }));

const globalStubs = {
  stubs: {
    'q-layout': { template: '<div class="stub-q-layout"><slot /></div>' },
    'q-header': { template: '<header class="stub-q-header"><slot /></header>' },
    'q-toolbar': { template: '<div class="stub-q-toolbar"><slot /></div>' },
    'q-toolbar-title': { template: '<div class="stub-q-toolbar-title"><slot /></div>' },
    'q-btn': {
      template: '<button class="stub-q-btn"><slot /></button>',
    },
    'q-btn-dropdown': { template: '<div class="stub-q-btn-dropdown"><slot /></div>' },
    'q-tooltip': { template: '<span class="stub-q-tooltip"><slot /></span>' },
    'q-drawer': {
      template: '<div class="stub-q-drawer"><slot /></div>',
      props: ['modelValue'],
    },
    'q-list': { template: '<div class="stub-q-list"><slot /></div>' },
    'q-item': {
      template: '<div class="stub-q-item"><slot /></div>',
      props: ['to'],
    },
    'q-item-section': {
      template: '<div class="stub-q-item-section"><slot /></div>',
      props: ['avatar'],
    },
    'q-item-label': {
      template: '<div class="stub-q-item-label"><slot /></div>',
      props: ['header'],
    },
    'q-icon': { template: '<span class="stub-q-icon">{{ name }}</span>', props: ['name'] },
    'q-page-container': { template: '<main class="stub-page-container"><slot /></main>' },
    'router-view': { template: '<div class="stub-router-view" />' },
  },
  directives: {
    ripple: {
      mounted: vi.fn(),
    },
  },
};

describe('MainLayout.vue', () => {
  it('rendert die Komponente ohne Fehler', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    expect(wrapper.exists()).toBe(true);
  });

  it('enthält einen Navigationsbereich', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    expect(wrapper.find('.stub-q-list').exists()).toBe(true);
  });

  it('enthält alle Navigationslinks (deutsch)', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Übersicht');
    expect(text).toContain('Stoffe');
    expect(text).toContain('Schnittmuster');
    expect(text).toContain('Wissen');
    expect(text).toContain('Projekte');
    expect(text).toContain('Stoffarten');
  });

  it('enthält das Category-Icon für den Stoffarten-Link', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const iconElements = wrapper.findAll('.stub-q-icon');
    const hasCategoryIcon = iconElements.some((el) => el.text() === 'category');
    expect(hasCategoryIcon).toBe(true);
  });

  it('hints once about an available Windows update without installing anything', async () => {
    isUpdaterSupported.mockReturnValue(true);
    checkForUpdate.mockResolvedValue({ version: '1.3.0' });
    notify.mockReset();

    const wrapper = mount(MainLayout, { global: globalStubs });
    await flushPromises();

    expect(checkForUpdate).toHaveBeenCalledTimes(1);
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({ message: expect.stringContaining('1.3.0') }),
    );
    wrapper.unmount();
  });

  it('does not run the update check on platforms without updater support', async () => {
    isUpdaterSupported.mockReturnValue(false);
    isTauri.mockReturnValue(false);
    checkForUpdate.mockReset();

    const wrapper = mount(MainLayout, { global: globalStubs });
    await flushPromises();

    expect(checkForUpdate).not.toHaveBeenCalled();
    wrapper.unmount();
  });

  it('hints about an available version on non-Windows Tauri builds', async () => {
    isUpdaterSupported.mockReturnValue(false);
    isTauri.mockReturnValue(true);
    checkUpdateHint.mockResolvedValue({ version: '1.3.0', notes: 'neu' });
    notify.mockReset();

    const wrapper = mount(MainLayout, { global: globalStubs });
    await flushPromises();

    expect(checkUpdateHint).toHaveBeenCalledTimes(1);
    expect(notify).toHaveBeenCalledWith(
      expect.objectContaining({ message: expect.stringContaining('1.3.0') }),
    );
    wrapper.unmount();
  });

  it('stays silent when the hint command reports nothing or fails', async () => {
    isUpdaterSupported.mockReturnValue(false);
    isTauri.mockReturnValue(true);
    notify.mockReset();

    checkUpdateHint.mockResolvedValue(null);
    const a = mount(MainLayout, { global: globalStubs });
    await flushPromises();
    expect(notify).not.toHaveBeenCalled();
    a.unmount();

    checkUpdateHint.mockRejectedValue(new Error('offline'));
    const b = mount(MainLayout, { global: globalStubs });
    await flushPromises();
    expect(notify).not.toHaveBeenCalled();
    b.unmount();

    // A plain browser (no Tauri) never asks at all.
    isTauri.mockReturnValue(false);
    checkUpdateHint.mockClear();
    const c = mount(MainLayout, { global: globalStubs });
    await flushPromises();
    expect(checkUpdateHint).not.toHaveBeenCalled();
    c.unmount();
  });
});
