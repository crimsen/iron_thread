/**
 * Tests für die GenericFile-Komponente (Multi-PDF-Manager für Schnittmuster).
 *
 * Prüft: neu hinzugefügte PDFs landen in `newFilePaths` (Emit), der Stern setzt
 * `mainFilePath` (Emit), und das Löschen einer Zeile entfernt den Pfad aus der
 * Keep-List bzw. den neuen Pfaden.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import GenericFile from 'src/components/generic/GenericFile.vue';

const { desktop, invoke, notify, openPath, shareFile } = vi.hoisted(() => ({
  desktop: vi.fn(() => false),
  invoke: vi.fn(),
  notify: vi.fn(),
  openPath: vi.fn(),
  shareFile: vi.fn(() => Promise.resolve()),
}));

// Utils: Datei/Thumbnail-Handling, Link-Import und Öffnen mocken.
vi.mock('src/utils', () => ({
  savePdfToDisk: vi.fn((file: File) => Promise.resolve(`/data/pattern/${file.name}`)),
  generatePdfThumbnail: vi.fn(() => Promise.resolve('/data/pattern/x.thumb.png')),
  ensurePdfThumbnail: vi.fn(() => Promise.resolve(true)),
  pdfThumbnailPath: vi.fn((p: string | null) =>
    p && /\.pdf$/i.test(p) ? p.replace(/\.pdf$/i, '.thumb.png') : null,
  ),
  shareFile,
  importPdfFromUrl: vi.fn(() =>
    Promise.resolve({ path: '/data/pattern/imported.pdf', name: 'imported.pdf' }),
  ),
}));

// `$q.notify` aus Quasar ersetzen (kein Quasar-Plugin in Vitest installiert).
vi.mock('quasar', () => ({
  useQuasar: () => ({ notify }),
  Notify: { create: notify },
}));

vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: vi.fn((p: string) => `asset://${p}`),
  invoke,
}));
vi.mock('@tauri-apps/plugin-opener', () => ({ openPath }));
vi.mock('src/utils/nativeDesktop', () => ({ isNativeDesktop: desktop }));

vi.mock('@tauri-apps/plugin-log', () => ({
  debug: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
}));

/** Quasar-Stubs: q-btn emittiert NICHT selbst `click` (Fallthrough-Listener feuert). */
const stubs = {
  'q-list': { template: '<div class="stub-list"><slot /></div>' },
  'q-item': { template: '<div class="stub-item"><slot /></div>' },
  'q-item-section': { template: '<div class="stub-item-section"><slot /></div>' },
  'q-item-label': { template: '<div class="stub-item-label"><slot /></div>' },
  'q-avatar': { template: '<div class="stub-avatar"><slot /></div>' },
  'q-img': { template: '<img class="stub-img" :src="src" />', props: ['src'] },
  'q-icon': { template: '<span class="stub-icon" />' },
  'q-btn': {
    template: '<button class="stub-btn" :data-icon="icon" :disabled="disable"><slot /></button>',
    props: ['icon', 'label', 'disable'],
  },
  'q-input': {
    name: 'QInput',
    template:
      '<div class="stub-input"><span class="stub-input-value">{{ modelValue }}</span></div>',
    props: ['modelValue', 'label', 'placeholder', 'disable'],
    emits: ['update:modelValue'],
  },
  'q-tooltip': { template: '<span class="stub-tooltip"><slot /></span>' },
  PdfPreview: {
    name: 'PdfPreview',
    template: '<div class="stub-pdf-preview" :data-file="filePath" :data-visible="modelValue" />',
    props: ['modelValue', 'filePath'],
  },
  'q-spinner-dots': { template: '<span class="stub-spinner" />' },
  qFile: {
    name: 'QFile',
    template: '<div class="stub-file"></div>',
    props: ['accept', 'multiple'],
  },
};

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

describe('GenericFile.vue', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    desktop.mockReturnValue(false);
    invoke.mockResolvedValue('/saved/copy.pdf');
  });

  it('zeigt einen Leerzustand, wenn keine PDFs vorhanden sind', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: [] },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('Noch kein PDF hinzugefügt');
  });

  it('rendert eine Zeile pro vorhandenem PDF', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    expect(wrapper.findAll('.stub-item')).toHaveLength(2);
    expect(wrapper.text()).toContain('a.pdf');
    expect(wrapper.text()).toContain('b.pdf');
  });

  // Regression #23: fehlende Thumbnails bestehender PDFs werden beim Öffnen geheilt.
  it('heilt fehlende Thumbnails der gelisteten PDFs beim Mounten', async () => {
    const utils = await import('src/utils');
    mount(GenericFile, {
      props: { modelValue: ['/data/pattern/a.pdf', '/data/pattern/b.pdf'] },
      global: { stubs },
    });
    await flush();

    expect(utils.ensurePdfThumbnail).toHaveBeenCalledWith('/data/pattern/a.pdf');
    expect(utils.ensurePdfThumbnail).toHaveBeenCalledWith('/data/pattern/b.pdf');
  });

  it('zeigt den Anzeigenamen statt des Dateinamens', () => {
    const wrapper = mount(GenericFile, {
      props: {
        modelValue: ['/data/pattern/a.pdf'],
        names: { '/data/pattern/a.pdf': 'Hose' },
      },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('Hose');
    expect(wrapper.text()).not.toContain('a.pdf');
  });

  it('fällt bei leerem Anzeigenamen auf den Dateinamen zurück', () => {
    const wrapper = mount(GenericFile, {
      props: {
        modelValue: ['/data/pattern/a.pdf'],
        names: { '/data/pattern/a.pdf': '   ' },
      },
      global: { stubs },
    });
    expect(wrapper.text()).toContain('a.pdf');
  });

  it('benennt eine Zeile inline um und emittiert die neuen Namen', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/data/pattern/a.pdf'] },
      global: { stubs },
    });

    await wrapper.find('.stub-btn[data-icon="edit"]').trigger('click');
    const renameInput = wrapper
      .findAllComponents({ name: 'QInput' })
      .find((c) => c.classes().includes('rename-input'))!;
    await renameInput.vm.$emit('update:modelValue', 'Hose');
    await renameInput.trigger('keyup', { key: 'Enter' });
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('update:names')?.at(-1)).toEqual([{ '/data/pattern/a.pdf': 'Hose' }]);
    expect(wrapper.text()).toContain('Hose');
  });

  it('schreibt zwei ausgewählte PDFs und emittiert ihre Pfade als newFilePaths', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: [] },
      global: { stubs },
    });

    const fileA = new File(['a'], 'a.pdf', { type: 'application/pdf' });
    const fileB = new File(['b'], 'b.pdf', { type: 'application/pdf' });
    await wrapper.findComponent({ name: 'QFile' }).vm.$emit('update:modelValue', [fileA, fileB]);
    await flush();
    await wrapper.vm.$nextTick();

    const paths = wrapper.emitted('update:paths');
    expect(paths?.at(-1)).toEqual([['/data/pattern/a.pdf', '/data/pattern/b.pdf']]);
    // Each picked file defaults to its original name.
    expect(wrapper.emitted('update:names')?.at(-1)).toEqual([
      { '/data/pattern/a.pdf': 'a.pdf', '/data/pattern/b.pdf': 'b.pdf' },
    ]);
    expect(wrapper.findAll('.stub-item')).toHaveLength(2);
  });

  it('setzt das Haupt-PDF per Stern-Tap (update:main)', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    const mains = wrapper.emitted('update:main');
    // Standard: erstes PDF ist Haupt-PDF.
    expect(mains?.at(-1)).toEqual(['/a.pdf']);

    // Zweiten Stern-Button finden und klicken.
    const starButtons = wrapper.findAll('.stub-btn[data-icon="star_border"]');
    await starButtons[0]!.trigger('click');

    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/b.pdf']);
  });

  it('entfernt beim Löschen einer Zeile den Pfad aus der Keep-List', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    const deleteButtons = wrapper.findAll('.stub-btn[data-icon="delete"]');
    await deleteButtons[0]!.trigger('click');

    expect(wrapper.emitted('update:modelValue')?.at(-1)).toEqual([['/b.pdf']]);
  });

  it('fällt auf das neue erste PDF zurück, wenn das Haupt-PDF gelöscht wird', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf', '/b.pdf'] },
      global: { stubs },
    });
    await wrapper.vm.$nextTick();

    // Haupt-PDF auf /b.pdf setzen.
    const starButtons = wrapper.findAll('.stub-btn[data-icon="star_border"]');
    await starButtons[0]!.trigger('click');
    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/b.pdf']);

    // /b.pdf löschen -> Haupt-PDF muss auf /a.pdf zurückfallen.
    const deleteButtons = wrapper.findAll('.stub-btn[data-icon="delete"]');
    await deleteButtons[1]!.trigger('click');

    expect(wrapper.emitted('update:main')?.at(-1)).toEqual(['/a.pdf']);
  });

  it('blendet im readonly-Modus alle Änderungs-Controls aus', () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/a.pdf'], readonly: true },
      global: { stubs },
    });
    expect(wrapper.find('.stub-btn[data-icon="delete"]').exists()).toBe(false);
    expect(wrapper.find('.stub-btn[data-icon="star_border"]').exists()).toBe(false);
    expect(wrapper.find('.stub-btn[data-icon="star"]').exists()).toBe(false);
    expect(wrapper.find('.stub-btn[data-icon="download"]').exists()).toBe(false);
  });

  // Regression #24: jede PDF-Zeile lässt sich in der Vorschau öffnen (nicht nur
  // das Haupt-PDF).
  it('öffnet die Vorschau beim Tippen auf eine PDF-Zeile', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/data/pattern/a.pdf', '/data/pattern/b.pdf'] },
      global: { stubs },
    });
    const labelSections = wrapper.findAll('.stub-item-section');
    // Pro Zeile: Avatar, Label, Side → das Label der zweiten Zeile ist Index 4.
    await labelSections[4]!.trigger('click');

    const preview = wrapper.find('.stub-pdf-preview');
    expect(preview.attributes('data-file')).toBe('/data/pattern/b.pdf');
    expect(preview.attributes('data-visible')).toBe('true');
  });

  it('öffnet PDFs unter Desktop separat in der System-App und kopiert nur gespeicherte PDFs', async () => {
    desktop.mockReturnValue(true);
    const wrapper = mount(GenericFile, {
      props: {
        modelValue: ['/data/pattern/original.pdf'],
        names: { '/data/pattern/original.pdf': 'Hose 38.pdf' },
        initialNewPaths: ['/data/pattern/pending.pdf'],
      },
      global: { stubs },
    });
    await flush();
    await wrapper.vm.$nextTick();

    const openButtons = wrapper.findAll('.stub-btn[aria-label="Öffnen"]');
    const copyButtons = wrapper.findAll('.stub-btn[aria-label="Kopie speichern …"]');
    expect(openButtons).toHaveLength(2);
    expect(copyButtons).toHaveLength(1);

    await openButtons[0]!.trigger('click');
    await openButtons[1]!.trigger('click');
    await copyButtons[0]!.trigger('click');

    expect(openPath).toHaveBeenNthCalledWith(1, '/data/pattern/original.pdf');
    expect(openPath).toHaveBeenNthCalledWith(2, '/data/pattern/pending.pdf');
    expect(shareFile).not.toHaveBeenCalled();
    expect(invoke).toHaveBeenCalledWith('save_media_copy', {
      source: '/data/pattern/original.pdf',
      suggestedName: 'Hose 38.pdf',
    });
  });

  it('behält mobil das Öffnen per shareFile und zeigt keine Kopie-Aktion', async () => {
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/data/pattern/original.pdf'] },
      global: { stubs },
    });

    await wrapper.find('.stub-btn[data-icon="open_in_new"]').trigger('click');

    expect(shareFile).toHaveBeenCalledWith('/data/pattern/original.pdf');
    expect(wrapper.find('.stub-btn[data-icon="save_alt"]').exists()).toBe(false);
  });

  it('behandelt das Abbrechen des Desktop-Speicherdialogs ohne Erfolgsmeldung', async () => {
    desktop.mockReturnValue(true);
    invoke.mockResolvedValueOnce(null);
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/data/pattern/original.pdf'] },
      global: { stubs },
    });

    await wrapper.find('.stub-btn[aria-label="Kopie speichern …"]').trigger('click');

    expect(notify).not.toHaveBeenCalled();
  });

  it('meldet Desktop-Öffnungs- und Speicherfehler getrennt', async () => {
    desktop.mockReturnValue(true);
    openPath.mockRejectedValueOnce(new Error('viewer unavailable'));
    invoke.mockRejectedValueOnce(new Error('save failed'));
    const wrapper = mount(GenericFile, {
      props: { modelValue: ['/data/pattern/original.pdf'] },
      global: { stubs },
    });

    await wrapper.find('.stub-btn[aria-label="Öffnen"]').trigger('click');
    await wrapper.find('.stub-btn[aria-label="Kopie speichern …"]').trigger('click');
    await flush();

    expect(notify).toHaveBeenNthCalledWith(1, {
      type: 'negative',
      message: 'Die Datei konnte nicht geöffnet werden.',
    });
    expect(notify).toHaveBeenNthCalledWith(2, {
      type: 'negative',
      message: 'Die Kopie konnte nicht gespeichert werden. Wähle einen anderen Namen oder Ort.',
    });
  });

  // ═════════════════════════════════════════════════════════
  // PDF-Import aus einem Link
  // ═════════════════════════════════════════════════════════

  describe('Import aus Link', () => {
    /** URL eintippen und den Import-Button klicken. */
    const enterUrlAndImport = async (wrapper: ReturnType<typeof mount>, url: string) => {
      await wrapper.findComponent({ name: 'QInput' }).vm.$emit('update:modelValue', url);
      await wrapper.vm.$nextTick();
      await wrapper.find('.stub-btn[data-icon="download"]').trigger('click');
      await flush();
      await wrapper.vm.$nextTick();
    };

    it('lädt das PDF über importPdfFromUrl, rendert das Thumbnail und emittiert den Pfad', async () => {
      const utils = await import('src/utils');
      const wrapper = mount(GenericFile, { props: { modelValue: [] }, global: { stubs } });

      await enterUrlAndImport(wrapper, 'https://example.com/pattern.pdf');

      expect(utils.importPdfFromUrl).toHaveBeenCalledWith('https://example.com/pattern.pdf');
      expect(utils.generatePdfThumbnail).toHaveBeenCalledWith('/data/pattern/imported.pdf');
      expect(wrapper.emitted('update:paths')?.at(-1)).toEqual([['/data/pattern/imported.pdf']]);
      // The backend-provided name becomes the row's display name.
      expect(wrapper.emitted('update:names')?.at(-1)).toEqual([
        { '/data/pattern/imported.pdf': 'imported.pdf' },
      ]);
      expect(wrapper.findAll('.stub-item')).toHaveLength(1);
    });

    it('deaktiviert den Import-Button bei leerem Feld', async () => {
      const wrapper = mount(GenericFile, { props: { modelValue: [] }, global: { stubs } });
      expect(wrapper.find('.stub-btn[data-icon="download"]').attributes('disabled')).toBeDefined();
    });

    it('zeigt eine verständliche Meldung statt des rohen Fehlercodes', async () => {
      const utils = await import('src/utils');
      vi.mocked(utils.importPdfFromUrl).mockRejectedValueOnce('download_failed');
      const wrapper = mount(GenericFile, { props: { modelValue: [] }, global: { stubs } });

      await enterUrlAndImport(wrapper, 'https://example.com/locked.pdf');

      expect(notify).toHaveBeenCalledWith(
        expect.objectContaining({ type: 'negative', message: expect.stringContaining('Browser') }),
      );
      expect(JSON.stringify(notify.mock.calls)).not.toContain('download_failed');
      expect(wrapper.emitted('update:paths')).toBeFalsy();
    });
  });

  // ═════════════════════════════════════════════════════════
  // Vorbefüllte Pfade (PDF vom Betriebssystem erhalten)
  // ═════════════════════════════════════════════════════════

  it('übernimmt initialNewPaths als neue PDFs (Thumbnail + Emit)', async () => {
    const utils = await import('src/utils');
    const wrapper = mount(GenericFile, {
      props: { modelValue: [], initialNewPaths: ['/data/pattern/handoff.pdf'] },
      global: { stubs },
    });
    await flush();
    await wrapper.vm.$nextTick();

    expect(utils.generatePdfThumbnail).toHaveBeenCalledWith('/data/pattern/handoff.pdf');
    expect(wrapper.emitted('update:paths')?.at(-1)).toEqual([['/data/pattern/handoff.pdf']]);
    expect(wrapper.findAll('.stub-item')).toHaveLength(1);
    expect(wrapper.text()).toContain('handoff.pdf');
  });

  it('übernimmt den Originalnamen einer OS-Übergabe als Anzeigenamen', async () => {
    const wrapper = mount(GenericFile, {
      props: {
        modelValue: [],
        initialNewPaths: ['/data/pattern/handoff.pdf'],
        initialNames: { '/data/pattern/handoff.pdf': 'Hose 38' },
      },
      global: { stubs },
    });
    await flush();
    await wrapper.vm.$nextTick();

    expect(wrapper.emitted('update:names')?.at(-1)).toEqual([
      { '/data/pattern/handoff.pdf': 'Hose 38' },
    ]);
    expect(wrapper.text()).toContain('Hose 38');
    expect(wrapper.text()).not.toContain('handoff.pdf');
  });
});
