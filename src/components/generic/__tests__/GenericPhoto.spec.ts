/**
 * Tests fuer GenericPhoto.vue
 *
 * Prueft:
 * - Anzeige von Platzhalter, gespeichertem Bild und lokaler Vorschau
 * - Reaktion auf Dateiauswahl (sofortige Vorschau via URL.createObjectURL)
 * - Loeschen des Bildes (lokal und gespeichert)
 * - Cleanup beim Zerstoeren der Komponente (URL.revokeObjectURL)
 * - Event-Emission (update:file) bei Auswahl und Loeschen
 * - Readonly-Modus (keine Upload-Moeglichkeit)
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { shallowMount } from '@vue/test-utils';
import GenericPhoto from 'src/components/generic/GenericPhoto.vue';

// convertFileSrc importieren, damit der Mock in Tests angesprochen werden kann
import { convertFileSrc } from '@tauri-apps/api/core';

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `converted-${path}`),
}));

const createMockFile = (name = 'test.jpg', type = 'image/jpeg'): File => {
  const blob = new Blob(['mock-image-content'], { type });
  return new File([blob], name, { type });
};

describe('GenericPhoto.vue', () => {
  let originalCreateObjectURL: typeof URL.createObjectURL;
  let originalRevokeObjectURL: typeof URL.revokeObjectURL;
  let mockCreateObjectURL: ReturnType<typeof vi.fn>;
  let mockRevokeObjectURL: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.clearAllMocks();
    originalCreateObjectURL = URL.createObjectURL;
    originalRevokeObjectURL = URL.revokeObjectURL;
    mockCreateObjectURL = vi.fn(() => 'blob:mocked-preview-url');
    mockRevokeObjectURL = vi.fn();
    // TypeScript mit 'exactOptionalPropertyTypes' erfordert einen expliziten Cast
    // für die zugewiesenen Mock-Funktionen, da vi.fn() einen anderen Typ
    // zurückgibt als URL.createObjectURL / URL.revokeObjectURL.
    URL.createObjectURL = mockCreateObjectURL as unknown as typeof URL.createObjectURL;
    URL.revokeObjectURL = mockRevokeObjectURL as unknown as typeof URL.revokeObjectURL;
  });

  afterEach(() => {
    URL.createObjectURL = originalCreateObjectURL;
    URL.revokeObjectURL = originalRevokeObjectURL;
  });

  // ── Rendering / Anzeige ──────────────────────────────────

  it('zeigt das Platzhalter-Bild wenn modelValue null und keine lokale Vorschau', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });
    const html = wrapper.html();
    expect(html).toContain('/upload_fabric.png');
  });

  it('zeigt keinen Löschen-Button wenn nur das Platzhalter-Bild sichtbar ist', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });
    // Kein Löschen-Button (negativ); Kamera/Galerie-Aktionen sind erlaubt.
    expect(wrapper.html()).not.toContain('glass-bg-negative');
  });

  it('zeigt convertFileSrc(modelValue) wenn modelValue gesetzt und keine lokale Vorschau', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/photo.jpg' },
    });
    expect(convertFileSrc).toHaveBeenCalledWith('/path/to/photo.jpg');
    const html = wrapper.html();
    expect(html).toContain('converted-/path/to/photo.jpg');
  });

  it('zeigt Loesch-Button wenn ein Bild angezeigt wird (modelValue vorhanden)', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/photo.jpg' },
    });
    const html = wrapper.html();
    expect(html).toContain('<q-btn');
  });

  it('versteckt den Löschen-Button im Readonly-Modus', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/photo.jpg', readonly: true },
    });
    // Der Teilen-Button bleibt verfügbar, der Löschen-Button (negativ) nicht.
    expect(wrapper.html()).not.toContain('glass-bg-negative');
  });

  // ── Lokale Vorschau bei Dateiauswahl ─────────────────────

  it('erzeugt sofort eine lokale Vorschau per createObjectURL bei Dateiauswahl', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();

    expect(mockCreateObjectURL).toHaveBeenCalledWith(file);
    const html = wrapper.html();
    expect(html).toContain('blob:mocked-preview-url');
  });

  it('emittiert "update:file" mit dem File bei Dateiauswahl', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('update:file')).toBeTruthy();
    // emitted gibt unknown[] | undefined zurück – mit ! und Typ-Assertion
    // sichern wir den Zugriff auf das erste Argument des ersten Emits ab.
    const fileEmit = wrapper.emitted('update:file')!;
    expect((fileEmit[0] as [File | undefined])[0]).toStrictEqual(file);
  });

  it('lokale Vorschau ueberschreibt convertFileSrc bei vorhandenem modelValue', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/existing.jpg' },
    });

    // Vorher: convertFileSrc
    expect(wrapper.html()).toContain('converted-/path/to/existing.jpg');

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();

    // Nachher: Object URL
    expect(wrapper.html()).toContain('blob:mocked-preview-url');
  });

  // ── Loeschen ──────────────────────────────────────────────

  it('entfernt lokale Vorschau und revokt Object URL bei Klick auf Loeschen', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();
    expect(mockCreateObjectURL).toHaveBeenCalled();
    expect(wrapper.html()).toContain('blob:mocked-preview-url');

    // deleteImage direkt aufrufen
    await (wrapper.vm as any).deleteImage();

    expect(mockRevokeObjectURL).toHaveBeenCalledWith('blob:mocked-preview-url');
    expect(wrapper.html()).toContain('/upload_fabric.png');
    expect(wrapper.html()).not.toContain('blob:mocked-preview-url');

    const emitted = wrapper.emitted('update:file');
    // emitted![..] liefert unknown – via Typ-Assertion als Array von Emit-Argumenten behandeln
    const lastEmit = emitted![emitted!.length - 1] as [File | undefined];
    expect(lastEmit[0]).toBeUndefined();
  });

  it('setzt modelValue auf null bei Loeschen eines gespeicherten Bildes', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/existing.jpg' },
    });

    await (wrapper.vm as any).deleteImage();

    expect(wrapper.emitted('update:modelValue')).toBeTruthy();
    const emitted = wrapper.emitted('update:modelValue');
    // emitted![..] liefert unknown – via Typ-Assertion als Array von Emit-Argumenten behandeln
    const lastEmit = emitted![emitted!.length - 1] as [string | null];
    expect(lastEmit[0]).toBeNull();
  });

  it('emittiert update:file mit undefined beim Loeschen eines gespeicherten Bildes', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/existing.jpg' },
    });

    await (wrapper.vm as any).deleteImage();

    const emitted = wrapper.emitted('update:file');
    // emitted![..] liefert unknown – via Typ-Assertion als Array von Emit-Argumenten behandeln
    const lastEmit = emitted![emitted!.length - 1] as [File | undefined];
    expect(lastEmit[0]).toBeUndefined();
  });

  // ── Cleanup ──────────────────────────────────────────────

  it('revokt Object URL beim Zerstoeren der Komponente (onBeforeUnmount)', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
    });

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();
    expect(mockCreateObjectURL).toHaveBeenCalled();

    wrapper.unmount();

    expect(mockRevokeObjectURL).toHaveBeenCalledWith('blob:mocked-preview-url');
  });

  // ── Readonly ─────────────────────────────────────────────

  it('zeigt kein q-file im Readonly-Modus', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null, readonly: true },
    });
    const html = wrapper.html();
    // Pruefe, dass q-file nicht als HTML-Element gerendert wird (nur als Kommentar)
    expect(html).toContain('<!--v-if-->');
    // Stelle sicher, dass kein q-file-Tag existiert (nur in Kommentaren)
    expect(html.match(/<q-file/g)).toBeNull();
  });
});
