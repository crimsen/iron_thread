import { mount } from '@vue/test-utils';
import { defineComponent, h } from 'vue';
import { describe, expect, it } from 'vitest';
import BodyMeasurements from '../BodyMeasurements.vue';

const stubs = {
  'q-btn-toggle': defineComponent({
    props: ['modelValue', 'options'],
    emits: ['update:modelValue'],
    setup(props, { emit }) {
      return () =>
        h(
          'div',
          props.options.map((option: { value: string; label: string }) =>
            h('button', { onClick: () => emit('update:modelValue', option.value) }, option.label),
          ),
        );
    },
  }),
  'q-dialog': defineComponent({
    props: ['modelValue'],
    emits: ['update:modelValue', 'hide'],
    setup(props, { slots }) {
      return () => (props.modelValue ? h('div', slots.default?.()) : null);
    },
  }),
  'q-card': defineComponent({
    setup(_, { slots }) {
      return () => h('div', slots.default?.());
    },
  }),
  'q-card-section': defineComponent({
    setup(_, { slots }) {
      return () => h('div', slots.default?.());
    },
  }),
  'q-card-actions': defineComponent({
    setup(_, { slots }) {
      return () => h('div', slots.default?.());
    },
  }),
  'q-input': defineComponent({
    props: ['modelValue'],
    emits: ['update:modelValue'],
    setup(props, { emit, attrs }) {
      return () =>
        h('input', {
          ...attrs,
          value: props.modelValue,
          onInput: (event: Event) =>
            emit('update:modelValue', (event.target as HTMLInputElement).value),
        });
    },
  }),
  'q-btn': defineComponent({
    props: ['label'],
    emits: ['click'],
    setup(props, { emit, slots }) {
      return () => h('button', { onClick: () => emit('click') }, [props.label, slots.default?.()]);
    },
  }),
};

describe('BodyMeasurements', () => {
  it('switches the approved figure between front and back and keeps all core front values visible', async () => {
    const wrapper = mount(BodyMeasurements, {
      global: { stubs },
      props: { modelValue: { height: 1.7, bust: 0.92 } },
    });

    expect(wrapper.find('[aria-label="Maßfigur von vorne"]').exists()).toBe(true);
    expect(wrapper.findAll('.figure-callouts [data-measurement-anchor]').length).toBe(12);
    expect(wrapper.text()).toContain('170 cm');
    expect(wrapper.text()).toContain('92 cm');

    await wrapper.get('.view-toggle button:nth-child(2)').trigger('click');
    expect(wrapper.find('[aria-label="Maßfigur von hinten"]').exists()).toBe(true);
    expect(wrapper.findAll('.figure-callouts [data-measurement-anchor]').length).toBe(3);
    expect(
      wrapper.find('.figure-callouts [data-measurement-anchor="shoulderWidth"]').exists(),
    ).toBe(true);
  });

  it('edits a figure value in its own popover and emits canonical metres', async () => {
    const wrapper = mount(BodyMeasurements, {
      global: { stubs },
      props: { modelValue: {} },
    });

    await wrapper.get('[data-measurement-anchor="height"]').trigger('click');
    await wrapper.get('input').setValue('172,5');
    await wrapper.get('.measurement-editor button:last-child').trigger('click');

    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual({ height: 1.725 });
  });

  it('emits invalid input and presents values without edit affordances in readonly mode', async () => {
    const editable = mount(BodyMeasurements, {
      global: { stubs },
      props: { modelValue: {} },
    });
    await editable.get('[data-measurement-anchor="height"]').trigger('click');
    await editable.get('input').setValue('999');
    await editable.get('.measurement-editor button:last-child').trigger('click');
    expect(editable.emitted('update:invalid')?.at(-1)?.[0]).toBe(true);

    const readonly = mount(BodyMeasurements, {
      global: { stubs },
      props: { readonly: true, modelValue: { height: 1.7 } },
    });
    expect(readonly.find('.figure-callouts [data-measurement-anchor]').exists()).toBe(false);
    expect(readonly.text()).toContain('170 cm');
  });
});
