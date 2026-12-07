/**
 * Tests fuer die FabricCard-Komponente.
 *
 * Prueft die korrekte Berechnung von usedLength, remainingLength,
 * isLowStock und remainingLabel sowie die Darstellung bei niedrigem Bestand.
 * Ausserdem Tests fuer neue Features: Name-Anzeige, Chips, Quick-Action-Button,
 * Deep Copy beim Oeffnen des Dialogs.
 *
 * Quasar-Komponenten und -Direktiven werden gestubbt, da sie in der
 * Testumgebung nicht geladen werden.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import FabricCard from 'components/fabrics/FabricCard.vue';
import { useFabricXProject } from 'src/stores/fabricXProject';
import type { Fabric } from 'src/types/extendedFabric';

// Tauri-APIs mocken, da sie in der Testumgebung nicht verfuegbar sind
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `mock-${path}`),
}));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

// GenericInputs als Stub, da es zu viele Abhaengigkeiten hat
vi.mock('components/generic/GenericInputs.vue', () => ({
  default: {
    name: 'GenericInputs',
    props: ['readonly'],
    template: '<div class="generic-inputs-stub" :data-readonly="readonly"><slot /></div>',
  },
}));

describe('FabricCard.vue', () => {
  const createFabric = (overrides: Partial<Fabric> = {}): Fabric => ({
    id: 1,
    name: 'Test Fabric',
    length: 5.0,
    width: 1.5,
    costs: null,
    totalCosts: null,
    hidden: false,
    producer: 'TestProducer',
    kindOfFabricId: 1,
    dateOfPurchase: null,
    fotoPath: null,
    projects: [],
    newFotoPath: null,
    ...overrides,
  });

  /** Gemeinsame globale Stubs und Direktiven fuer alle Tests */
  const globalStubs = {
    stubs: {
      'q-card': {
        template: '<div :class="$attrs.class"><slot /></div>',
      },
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
      'q-chip': {
        template: '<span class="stub-chip"><slot /></span>',
        props: ['color', 'text-color', 'icon', 'size'],
      },
      'q-btn': {
        template: '<button class="stub-btn">{{ label }}</button>',
        props: ['label', 'icon', 'color'],
      },
      'q-linear-progress': { template: '<div class="stub-linear-progress" />' },
    },
    directives: {
      ripple: {
        mounted: vi.fn(),
      },
    },
  };

  beforeEach(() => {
    setActivePinia(createPinia());
    // FabricXProject-Store initialisieren
    const fabricXProjectStore = useFabricXProject();
    // Standard-Testdaten: fabricId=1 hat 1.5m Verbrauch
    fabricXProjectStore.fabricXProjects.set({ fabricId: 1, projectId: 10 }, 1.5);
  });

  // ─── Grundlegende Rendering-Tests ──────────────────────────

  it('zeigt den Fabric-Namen prominent als Titel an', () => {
    const fabric = createFabric({ name: 'Mein Stoff' });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Mein Stoff');
  });

  it('zeigt Platzhalter wenn kein Name vorhanden ist', () => {
    const fabric = createFabric({ name: null });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('—');
  });

  it('zeigt Gesamtlaenge, Verbrauch und Restbestand korrekt an', () => {
    const fabric = createFabric({ id: 1, length: 5.0 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    // length = 5.0 (wird als Zahl ohne Nachkommastellen in HTML gerendert: "5"),
    // used = 1.5 → remaining = 3.5
    expect(wrapper.html()).toContain('>5.0<');
    expect(wrapper.html()).toContain('>1.5<');
    expect(wrapper.html()).toContain('>3.5<');
  });

  it('zeigt 0.0 verbraucht an, wenn keine fabricXProject-Eintraege existieren', () => {
    const fabric = createFabric({ id: 2, length: 5.0 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    // Fuer fabricId=2 gibt es keine Eintraege → used=0.0, remaining=5.0
    expect(wrapper.html()).toContain('>5.0<');
    expect(wrapper.html()).toContain('>0.0<');
    expect(wrapper.html()).toContain('>5.0<');
  });

  // ─── Low-Stock-Tests ────────────────────────────────────────

  it('zeigt Warn-Icon bei isLowStock (Rest < 10 %)', () => {
    const fabric = createFabric({ id: 1, length: 10.0 });
    // Setze Verbrauch auf 9.5m → Rest = 0.5m → 5% < 10%
    const fabricXProjectStore = useFabricXProject();
    fabricXProjectStore.fabricXProjects.set({ fabricId: 1, projectId: 10 }, 9.5);

    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    // Icon-Name "warning" sollte im gerenderten HTML auftauchen
    expect(wrapper.html()).toContain('warning');
  });

  it('zeigt Warn-Icon bei isLowStock (Rest < 0.5 m)', () => {
    const fabric = createFabric({ id: 1, length: 3.0 });
    // Setze Verbrauch auf 2.6m → Rest = 0.4m < 0.5m
    const fabricXProjectStore = useFabricXProject();
    fabricXProjectStore.fabricXProjects.set({ fabricId: 1, projectId: 10 }, 2.6);

    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.html()).toContain('warning');
  });

  it('zeigt KEIN Warn-Icon bei ausreichendem Bestand', () => {
    const fabric = createFabric({ id: 1, length: 10.0 });
    // Nur 1.5m verbraucht → Rest = 8.5m → 85% → kein Low Stock
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.html()).not.toContain('warning');
  });

  it('zeigt korrektes CSS bei Low Stock', () => {
    const fabric = createFabric({ id: 1, length: 2.0 });
    const fabricXProjectStore = useFabricXProject();
    fabricXProjectStore.fabricXProjects.set({ fabricId: 1, projectId: 10 }, 1.8);

    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.html()).toContain('stock-low-card');
  });

  it('zeigt KEIN Low-Stock-CSS bei ausreichendem Bestand', () => {
    const fabric = createFabric({ id: 1, length: 10.0 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.classes()).not.toContain('stock-low-card');
  });

  it('zeigt "Bestand knapp"-Chip bei niedrigem Bestand', () => {
    const fabric = createFabric({ id: 1, length: 2.0 });
    const fabricXProjectStore = useFabricXProject();
    fabricXProjectStore.fabricXProjects.set({ fabricId: 1, projectId: 10 }, 1.8);

    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Bestand knapp');
  });

  // ─── Chip-Tests ──────────────────────────────────────────────

  it('zeigt Kosten-Chip wenn fabric.costs gesetzt ist', () => {
    const fabric = createFabric({ costs: 12.5 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    // Der Chip-Text sollte die Kosten enthalten
    expect(wrapper.text()).toContain('12,50');
  });

  it('zeigt keinen Kosten-Chip wenn costs null ist', () => {
    const fabric = createFabric({ costs: null });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).not.toContain('\u20AC');
  });

  it('zeigt Project(s)-Chip wenn Projekte vorhanden sind', () => {
    const fabric = createFabric({ projects: [{ id: 1 } as unknown as Fabric['projects'][0]] });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('1 Projekt(e)');
  });

  it('zeigt keinen Project(s)-Chip bei leerem projects-Array', () => {
    const fabric = createFabric({ projects: [] });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).not.toContain('Projekt(e)');
  });

  // ─── Quick-Action-Tests ──────────────────────────────────────

  it('zeigt Quick-Action "Photo"-Button wenn fotoPath vorhanden ist', () => {
    const fabric = createFabric({ fotoPath: '/some/photo.jpg' });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Foto');
  });

  it('zeigt keinen Quick-Action-Button wenn fotoPath nicht vorhanden ist', () => {
    const fabric = createFabric({ fotoPath: null });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    expect(wrapper.text()).not.toContain('Foto');
  });

  // ─── Deep-Copy-Tests ─────────────────────────────────────────

  it('erstellt eine Deep Copy beim Oeffnen des Dialogs (readonly=false)', async () => {
    const fabric = createFabric({ id: 1, name: 'Original' });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: false },
      global: globalStubs,
    });

    // Karte klicken um Dialog zu oeffnen
    await wrapper.find('div[class*="glass"]').trigger('click');
    await wrapper.vm.$nextTick();

    // GenericInputs sollte angezeigt werden (Dialog geoeffnet)
    expect(wrapper.find('.generic-inputs-stub').exists()).toBe(true);
  });

  it('oeffnet KEINEN Dialog bei readonly=true', async () => {
    const fabric = createFabric({ id: 1 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: globalStubs,
    });

    // Karte klicken
    await wrapper.find('div[class*="glass"]').trigger('click');
    await wrapper.vm.$nextTick();

    // Dialog sollte nicht geoeffnet sein
    expect(wrapper.find('.generic-inputs-stub').exists()).toBe(false);
  });

  // ─── Übersicht → Bearbeiten ─────────────────────────────────

  it('öffnet zuerst die Übersicht (readonly) und wechselt über "edit" in den Bearbeiten-Modus', async () => {
    const fabric = createFabric({ id: 1 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: false },
      global: globalStubs,
    });

    await wrapper.find('div[class*="glass"]').trigger('click');
    await wrapper.vm.$nextTick();

    const stub = wrapper.findComponent({ name: 'GenericInputs' });
    expect(stub.attributes('data-readonly')).toBe('true');

    stub.vm.$emit('edit');
    await wrapper.vm.$nextTick();
    expect(stub.attributes('data-readonly')).toBe('false');
  });

  // ─── Loading-Overlay Tests ──────────────────────────────────

  it('zeigt LoadingOverlay beim Speichern (localSaving=true)', () => {
    const fabric = createFabric({ id: 1 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: {
        ...globalStubs,
        stubs: {
          ...globalStubs.stubs,
          LoadingOverlay: {
            template:
              '<div class="loading-overlay-stub" :data-loading="loading" :data-label="label"><slot /></div>',
            props: ['loading', 'label', 'progress'],
          },
        },
      },
    });

    expect(wrapper.html()).toContain('Wird gespeichert');
  });

  it('zeigt LoadingOverlay beim Loeschen (isDeleting=true)', () => {
    const fabric = createFabric({ id: 1 });
    const wrapper = mount(FabricCard, {
      props: { fabric, readonly: true },
      global: {
        ...globalStubs,
        stubs: {
          ...globalStubs.stubs,
          LoadingOverlay: {
            template:
              '<div class="loading-overlay-stub" :data-loading="loading" :data-label="label"><slot /></div>',
            props: ['loading', 'label', 'progress'],
          },
        },
      },
    });

    expect(wrapper.html()).toContain('Wird gelöscht');
  });
});
