import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { QFile } from 'quasar';
import KnowledgeEditor from '../KnowledgeEditor.vue';
import { emptyKnowledge } from '../knowledgeDraft';
import type { KnowledgeWrite } from 'src/types/extendedKnowledge';

const save = vi.hoisted(() => vi.fn());
vi.mock('src/stores/knowledgeStore', () => ({
  useKnowledgeStore: () => ({ saveKnowledge: save }),
}));
vi.mock('src/utils', () => ({
  saveFileToDisk: vi.fn(async (file: File) => `/app/knowledge/${file.name}`),
  generatePdfThumbnail: vi.fn(),
  importPdfFromUrl: vi.fn(),
}));

const slots = { template: '<div><slot /></div>' };
const stubs = {
  'q-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /></div>' },
  'q-card': slots,
  'q-card-section': slots,
  'q-card-actions': slots,
  'q-form': { template: '<form><slot /></form>' },
  'q-btn': { props: ['label'], template: '<button>{{ label }}<slot /></button>' },
  'q-input': {
    props: ['label', 'modelValue'],
    template:
      '<input :aria-label="label" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
  'q-option-group': {
    props: ['modelValue'],
    template:
      '<button type="button" class="separate" @click="$emit(\'update:modelValue\', \'separate\')">Separate</button>',
  },
  'q-icon': true,
  'q-file': true,
  'q-expansion-item': true,
  'q-editor': {
    props: ['modelValue'],
    template:
      '<textarea :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
  },
};

const initialFiles = [
  { path: '/data/knowledge/1.pdf', displayName: 'Anleitung.pdf' },
  { path: '/data/knowledge/2.png', displayName: 'Skizze.png' },
];

beforeEach(() => {
  save.mockReset();
  save.mockImplementation(async (data: KnowledgeWrite) => ({ ...data, id: data.name }));
});

describe('KnowledgeEditor', () => {
  it('keeps the rejected names from a mixed QFile selection and clears them on a valid selection', async () => {
    const wrapper = mount(KnowledgeEditor, {
      props: { entry: emptyKnowledge(null) },
      global: {
        provide: { _q_: { dark: { isActive: false }, lang: { label: { clear: 'Clear' } } } },
        components: { QFile },
        stubs: { ...stubs, 'q-file': false },
      },
    });
    const input = wrapper.get('input[type="file"]');
    Object.defineProperty(input.element, 'files', {
      configurable: true,
      writable: true,
      value: [new File(['x'], 'skizze.png'), new File(['x'], 'notizen.txt')],
    });
    await input.trigger('change');
    await flushPromises();
    expect(wrapper.text()).toContain('notizen.txt');
    expect(
      wrapper
        .findAll<HTMLInputElement>('input[aria-label="Dateiname"]')
        .map((input) => input.element.value),
    ).toContain('skizze.png');
    Object.defineProperty(input.element, 'files', {
      configurable: true,
      writable: true,
      value: [new File(['x'], 'foto.jpg')],
    });
    await input.trigger('change');
    await flushPromises();
    expect(wrapper.text()).not.toContain('notizen.txt');
    wrapper.unmount();
  });
  it('keeps unsaved changes and explains a metadata conflict without retrying', async () => {
    save.mockRejectedValueOnce('validation error: knowledge_metadata_conflict');
    const entry = { ...emptyKnowledge(null), id: 'existing', name: 'Alt', notes: '<p>Alt</p>' };
    const wrapper = mount(KnowledgeEditor, { props: { entry, initialFiles }, global: { stubs } });
    await wrapper.get('input[aria-label="Titel"]').setValue('Mein Titel');
    await wrapper.get('textarea').setValue('<p>Meine Notiz</p>');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(wrapper.text()).toContain('auf einem anderen Gerät');
    expect(wrapper.get<HTMLInputElement>('input[aria-label="Titel"]').element.value).toBe(
      'Mein Titel',
    );
    expect(wrapper.get<HTMLTextAreaElement>('textarea').element.value).toContain('Meine Notiz');
    expect(wrapper.findAll('input[aria-label="Dateiname"]')).toHaveLength(2);
    expect(save).toHaveBeenCalledOnce();
    expect(wrapper.emitted('saved')).toBeUndefined();
    wrapper.unmount();
  });
  it('saves notes-only entries in the selected folder', async () => {
    const wrapper = mount(KnowledgeEditor, {
      props: { entry: emptyKnowledge('folder') },
      global: { stubs },
    });
    await wrapper.get('input[aria-label="Titel"]').setValue('Saum');
    await wrapper.get('textarea').setValue('<p>Stecknadeln quer setzen.</p>');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(save).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        name: 'Saum',
        notes: '<p>Stecknadeln quer setzen.</p>',
        folderId: 'folder',
        newFiles: [],
      }),
    );
    wrapper.unmount();
  });

  it('saves multiple files together when grouping is not changed', async () => {
    const wrapper = mount(KnowledgeEditor, {
      props: { entry: emptyKnowledge(null), initialFiles },
      global: { stubs },
    });
    await wrapper.get('input[aria-label="Titel"]').setValue('Grundlagen');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(save).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ name: 'Grundlagen', newFiles: initialFiles }),
    );
    wrapper.unmount();
  });

  it('saves one entry per file and retries only the remainder after a partial failure', async () => {
    save.mockResolvedValueOnce({ id: 'pdf' }).mockRejectedValueOnce(new Error('save'));
    const wrapper = mount(KnowledgeEditor, {
      props: { entry: emptyKnowledge(null), initialFiles },
      global: { stubs },
    });
    await wrapper.get('.separate').trigger('click');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(wrapper.text()).toContain('Einige Einträge wurden bereits gespeichert');
    expect(save).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({ name: 'Anleitung', newFiles: [initialFiles[0]] }),
    );
    expect(save).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ name: 'Skizze', newFiles: [initialFiles[1]] }),
    );
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(save).toHaveBeenCalledTimes(3);
    expect(save).toHaveBeenNthCalledWith(
      3,
      expect.objectContaining({ name: 'Skizze', newFiles: [initialFiles[1]] }),
    );
    wrapper.unmount();
  });
});
