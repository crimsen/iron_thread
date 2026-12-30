import { mount } from '@vue/test-utils';
import { defineComponent, h, reactive } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  loadPersons: vi.fn(),
  persons: [] as Array<Record<string, unknown>>,
}));

vi.mock('src/stores/personStore', () => ({
  usePersonStore: () => reactive({ persons: mocks.persons, loadPersons: mocks.loadPersons }),
}));
vi.mock('@tauri-apps/api/core', () => ({
  convertFileSrc: (path: string) => `mock-src://${path}`,
}));

import PersonSelect from '../PersonSelect.vue';

const person = {
  id: 'pe1',
  name: 'Anna',
  notes: null,
  measurements: { height: 1.68, bust: 0.92 },
  fotoPath: '/data/person/a.jpg',
  fotoPreviewPath: '/data/person/a.preview.jpg',
  newFotoPath: null,
};

const stubs = {
  'q-select': defineComponent({
    props: ['modelValue', 'options', 'label'],
    setup(props, { slots }) {
      return () =>
        h('div', { class: 'q-select-stub' }, [
          slots.prepend?.(),
          slots.option
            ? (props.options as Array<Record<string, unknown>>).map((opt) =>
                slots.option!({ itemProps: {}, opt }),
              )
            : null,
        ]);
    },
  }),
  'q-input': defineComponent({
    props: ['modelValue', 'label'],
    setup(props, { slots }) {
      return () => h('div', { class: 'q-input-stub' }, [slots.prepend?.(), props.modelValue]);
    },
  }),
  'q-item': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-item-stub' }, slots.default?.());
    },
  }),
  'q-item-section': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-item-section-stub' }, slots.default?.());
    },
  }),
  'q-item-label': defineComponent({
    setup(_, { slots }) {
      return () => h('span', slots.default?.());
    },
  }),
  'q-avatar': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-avatar-stub' }, slots.default?.());
    },
  }),
  'q-img': defineComponent({
    props: ['src'],
    setup(props) {
      return () => h('img', { class: 'q-img-stub', src: props.src });
    },
  }),
  'q-icon': defineComponent({
    setup() {
      return () => h('span', { class: 'q-icon-stub' });
    },
  }),
  'q-btn': defineComponent({
    props: ['label'],
    setup(props, { slots }) {
      return () => h('button', { class: 'q-btn-stub' }, [props.label, slots.default?.()]);
    },
  }),
  'q-dialog': defineComponent({
    props: ['modelValue'],
    setup(props, { slots }) {
      return () =>
        props.modelValue ? h('div', { class: 'q-dialog-stub' }, slots.default?.()) : null;
    },
  }),
  'q-card': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-card-stub' }, slots.default?.());
    },
  }),
  'q-toolbar': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-toolbar-stub' }, slots.default?.());
    },
  }),
  'q-toolbar-title': defineComponent({
    setup(_, { slots }) {
      return () => h('div', slots.default?.());
    },
  }),
  'q-card-section': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-card-section-stub' }, slots.default?.());
    },
  }),
  'q-card-actions': defineComponent({
    setup(_, { slots }) {
      return () => h('div', { class: 'q-card-actions-stub' }, slots.default?.());
    },
  }),
  BodyMeasurements: defineComponent({
    props: ['modelValue', 'readonly'],
    setup(props) {
      return () => h('div', { class: 'body-measurements-stub' }, JSON.stringify(props.modelValue));
    },
  }),
};

describe('PersonSelect', () => {
  beforeEach(() => {
    mocks.persons.splice(0, mocks.persons.length, person);
    mocks.loadPersons.mockClear();
  });

  it('zeigt Thumbnail und Name in Auswahl und Optionen', () => {
    const wrapper = mount(PersonSelect, {
      props: { modelValue: 'pe1', label: 'Person' },
      global: { stubs },
    });

    expect(mocks.loadPersons).toHaveBeenCalledOnce();
    expect(wrapper.find('.q-select-stub .q-img-stub').attributes('src')).toBe(
      'mock-src:///data/person/a.preview.jpg',
    );
    expect(wrapper.findAll('.q-item-section-stub .q-img-stub')).toHaveLength(1);
    expect(wrapper.text()).toContain('Anna');
  });

  it('öffnet über „Maße anzeigen“ die Maße der gewählten Person', async () => {
    const wrapper = mount(PersonSelect, {
      props: { modelValue: 'pe1', label: 'Person' },
      global: { stubs },
    });

    expect(wrapper.find('.q-dialog-stub').exists()).toBe(false);
    const button = wrapper.findAll('.q-btn-stub').find((b) => b.text().includes('Maße anzeigen'));
    expect(button).toBeDefined();
    await button!.trigger('click');

    expect(wrapper.find('.q-dialog-stub .body-measurements-stub').text()).toContain(
      '"height":1.68',
    );
  });

  it('blendet den Maße-Button ohne gewählte Person aus', () => {
    const wrapper = mount(PersonSelect, {
      props: { modelValue: null, label: 'Person' },
      global: { stubs },
    });
    expect(wrapper.text()).not.toContain('Maße anzeigen');
  });
});
