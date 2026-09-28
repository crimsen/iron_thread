/**
 * Tests für das MainLayout.
 *
 * Prüft, ob die Navigationsleiste korrekt gerendert wird und
 * einen Link zur Stoffarten-Verwaltung (Kind of Fabrics) enthält.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import MainLayout from 'src/layouts/MainLayout.vue';

// Quasar-Komponenten als Stubs, da sie viele Abhängigkeiten haben (usw.)
const globalStubs = {
  stubs: {
    'q-layout': { template: '<div class="stub-q-layout"><slot /></div>' },
    'q-header': { template: '<header class="stub-q-header"><slot /></header>' },
    'q-toolbar': { template: '<div class="stub-q-toolbar"><slot /></div>' },
    'q-btn': {
      template: '<button class="stub-q-btn" @click="$emit(\'click\')"><slot /></button>',
    },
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
    // Die Stub-QList repräsentiert die Navigationsliste
    const list = wrapper.find('.stub-q-list');
    expect(list.exists()).toBe(true);
  });

  it('enthält einen Link zur Dashboard-Seite', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Dashboard');
  });

  it('enthält einen Link zur Fabrics-Seite', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Fabrics');
  });

  it('enthält einen Link zur Patterns-Seite', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Patterns');
  });

  it('enthält einen Link zur Projects-Seite', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Projects');
  });

  it('enthält einen Link zur Kind-of-Fabrics-Seite (Stoffarten-Verwaltung)', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    const text = wrapper.text();
    expect(text).toContain('Kind of Fabrics');
  });

  it('enthält das Category-Icon für den Kind-of-Fabrics-Link', () => {
    const wrapper = mount(MainLayout, { global: globalStubs });
    // Prüfe, ob ein span-Element mit der CSS-Klasse 'stub-q-icon' vorhanden ist,
    // das den Icon-Namen 'category' enthält
    const iconElements = wrapper.findAll('.stub-q-icon');
    const hasCategoryIcon = iconElements.some((el) => el.text() === 'category');
    expect(hasCategoryIcon).toBe(true);
  });
});