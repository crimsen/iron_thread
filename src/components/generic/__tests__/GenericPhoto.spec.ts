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
import { Notify } from 'quasar';
import { convertFileSrc } from '@tauri-apps/api/core';

const {
  desktop,
  mobile,
  pickFiles,
  pickImageToDisk,
  takePhotoToDisk,
  invoke,
  openPath,
  notify,
  shareFile,
} = vi.hoisted(() => ({
  desktop: vi.fn(() => false),
  mobile: vi.fn(() => false),
  pickFiles: vi.fn(),
  pickImageToDisk: vi.fn(),
  takePhotoToDisk: vi.fn(),
  invoke: vi.fn(),
  openPath: vi.fn(),
  notify: vi.fn(),
  shareFile: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((path: string) => `converted-${path}`),
  invoke,
}));
vi.mock('@tauri-apps/plugin-opener', () => ({ openPath }));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: desktop, isNativeMobile: mobile }));
vi.mock('src/utils', () => ({
  pickImageToDisk,
  shareFile,
  takePhotoToDisk,
}));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  Notify: { create: notify },
}));

/** q-file-Stub, der die native `pickFiles`-Methode nachbildet. */
const qFileStub = { name: 'QFile', template: '<input type="file" />', methods: { pickFiles } };
const photoStubs = { 'q-file': qFileStub };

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
    desktop.mockReturnValue(false);
    mobile.mockReturnValue(false);
    pickImageToDisk.mockResolvedValue(null);
    takePhotoToDisk.mockResolvedValue(null);
    invoke.mockResolvedValue('/saved/copy.jpg');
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

  it('bevorzugt previewPath gegenüber dem Original', () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/original.jpg', previewPath: '/path/to/preview.jpg' },
    });
    expect(convertFileSrc).toHaveBeenCalledWith('/path/to/preview.jpg');
    const html = wrapper.html();
    expect(html).toContain('converted-/path/to/preview.jpg');
    expect(html).not.toContain('converted-/path/to/original.jpg');
  });

  it('fällt bei Ladefehler der Vorschau auf das Original zurück', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/original.jpg', previewPath: '/path/to/broken.jpg' },
    });
    expect(wrapper.html()).toContain('converted-/path/to/broken.jpg');

    (wrapper.vm as any).onImageError();
    await wrapper.vm.$nextTick();

    const html = wrapper.html();
    expect(html).toContain('converted-/path/to/original.jpg');
    expect(html).not.toContain('converted-/path/to/broken.jpg');
  });

  it('neue lokale Vorschau hat Vorrang vor previewPath und Original', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/path/to/original.jpg', previewPath: '/path/to/preview.jpg' },
    });

    const file = createMockFile();
    (wrapper.vm as any).imageFile = file;
    await wrapper.vm.$nextTick();

    expect(wrapper.html()).toContain('blob:mocked-preview-url');
    expect(wrapper.html()).not.toContain('converted-/path/to/preview.jpg');
  });

  it('öffnet und speichert auf Desktop nur das gespeicherte Original', async () => {
    desktop.mockReturnValue(true);
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/app/fabric/original.jpg' },
    });

    expect(wrapper.html()).toContain('converted-/app/fabric/original.jpg');
    expect(wrapper.find('q-btn[aria-label="Öffnen"]').exists()).toBe(true);

    await wrapper.find('q-btn[aria-label="Öffnen"]').trigger('click');
    await wrapper.find('q-btn[aria-label="Kopie speichern …"]').trigger('click');

    expect(openPath).toHaveBeenCalledWith('/app/fabric/original.jpg');
    expect(invoke).toHaveBeenCalledWith('save_media_copy', {
      source: '/app/fabric/original.jpg',
      suggestedName: 'original.jpg',
    });
    expect(Notify.create).toHaveBeenCalledWith({
      type: 'positive',
      message: 'Kopie gespeichert',
    });
  });

  it('behält mobil das Teilen und bietet für ein noch nicht gespeichertes Bild keine Desktop-Aktion', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: '/app/fabric/original.jpg' },
    });
    await wrapper.find('q-btn[icon="share"]').trigger('click');
    expect(shareFile).toHaveBeenCalledWith('/app/fabric/original.jpg');

    desktop.mockReturnValue(true);
    const pending = shallowMount(GenericPhoto, { props: { modelValue: null } });
    expect(pending.find('[aria-label="Öffnen"]').exists()).toBe(false);
    expect(pending.find('[aria-label="Kopie speichern …"]').exists()).toBe(false);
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

  // ── Nativer Picker vs. Web-Input ─────────────────────────

  it('öffnet auf Desktop den Galerie-Input direkt und nutzt nicht den nativen Picker', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
      global: { stubs: photoStubs },
    });

    await wrapper.find('q-btn[icon="photo_library"]').trigger('click');

    expect(pickFiles).toHaveBeenCalledTimes(1);
    expect(pickImageToDisk).not.toHaveBeenCalled();
  });

  it('öffnet auf Desktop den Kamera-Input direkt und nutzt nicht die native Kamera', async () => {
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
      global: { stubs: photoStubs },
    });

    await wrapper.find('q-btn[icon="photo_camera"]').trigger('click');

    expect(pickFiles).toHaveBeenCalledTimes(1);
    expect(takePhotoToDisk).not.toHaveBeenCalled();
  });

  it('nutzt mobil zuerst den nativen Galerie-Picker', async () => {
    mobile.mockReturnValue(true);
    pickImageToDisk.mockResolvedValue('/app/fabric/picked.jpg');
    const wrapper = shallowMount(GenericPhoto, {
      props: { modelValue: null },
      global: { stubs: photoStubs },
    });

    await wrapper.find('q-btn[icon="photo_library"]').trigger('click');

    expect(pickImageToDisk).toHaveBeenCalledWith('fabric', expect.any(Function));
    expect(pickFiles).not.toHaveBeenCalled();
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
