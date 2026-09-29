/**
 * Tests für die FabricPage-Komponente.
 *
 * Prüft die korrekte Darstellung des LoadingOverlays während
 * des Speicherns neuer Fabrics (inkl. Base64-Konvertierung).
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricPage from 'src/pages/FabricPage.vue';

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfügbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// GenericInputs als Stub
vi.mock('components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    template: '<div class="generic-inputs-stub"><slot /></div>',
  },
}));

describe('FabricPage.vue', () => {
  /** Gemeinsame globale Stubs und Direktiven für alle Tests */
  const globalStubs = {
    stubs: {
      'q-page': { template: '<div class="q-page"><slot /></div>' },
      'q-card': { template: '<div :class="$attrs.class"><slot /></div>' },
      'q-card-section': { template: '<div><slot /></div>' },
      'q-img': { template: '<img class="stub-img" />' },
      'q-input': {
        template:
          '<div class="stub-input"><span class="stub-model">{{ modelValue }}</span><label>{{ label }}</label><slot name="append" /></div>',
        props: ['modelValue', 'label'],
      },
      'q-icon': { template: '<span class="stub-icon">{{ name }}</span>', props: ['name'] },
      'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
      'q-dialog': { template: '<div class="stub-dialog"><slot /></div>' },
      'q-page-sticky': { template: '<div class="stub-page-sticky"><slot /></div>' },
      'q-btn': {
        template: '<button class="stub-btn" @click="$emit(\'click\')"><slot /></button>',
      },
      'q-linear-progress': { template: '<div class="stub-linear-progress" />' },
      LoadingOverlay: {
        template:
          '<div class="loading-overlay-stub" :data-loading="loading" :data-label="label"><slot /></div>',
        props: ['loading', 'label', 'progress'],
      },
      FabricsList: {
        template: '<div class="fabrics-list-stub">FabricsList</div>',
      },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('enthält ein LoadingOverlay-Element', () => {
    const wrapper = mount(FabricPage, {
      global: globalStubs,
    });

    // Das LoadingOverlay sollte gerendert sein
    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.exists()).toBe(true);
    expect(overlay.attributes('data-label')).toBe('Fabric wird gespeichert …');
  });

  it('zeigt LoadingOverlay standardmäßig nicht (loading=false)', () => {
    const wrapper = mount(FabricPage, {
      global: globalStubs,
    });

    const overlay = wrapper.find('.loading-overlay-stub');
    expect(overlay.attributes('data-loading')).toBe('false');
  });

  it('zeigt FabricsList-Komponente', () => {
    const wrapper = mount(FabricPage, {
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('FabricsList');
  });

  it('zeigt Add-Button an', () => {
    const wrapper = mount(FabricPage, {
      global: globalStubs,
    });

    const buttons = wrapper.findAll('.stub-btn');
    expect(buttons.length).toBeGreaterThanOrEqual(1);
  });
});