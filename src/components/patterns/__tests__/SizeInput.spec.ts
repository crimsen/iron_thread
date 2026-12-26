/**
 * Tests for SizeInput.vue (chips/text mode host).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import SizeInput from 'src/components/patterns/SizeInput.vue';
import type { SizeSpec } from 'src/components/patterns/sizes';

const globalStubs = {
  stubs: {
    'q-btn-toggle': {
      name: 'QBtnToggle',
      props: ['modelValue', 'options'],
      emits: ['update:modelValue'],
      template: '<div class="stub-toggle" />',
    },
    'q-input': {
      name: 'QInput',
      template:
        '<input class="stub-input" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
      props: ['modelValue', 'placeholder', 'hint', 'error'],
      emits: ['update:modelValue'],
    },
    'q-chip': { template: '<span class="stub-chip"><slot /></span>', props: ['dense'] },
    'q-btn': {
      template: '<button class="stub-btn"><slot />{{ label }}</button>',
      props: ['label', 'icon'],
    },
  },
};

/** Switch the host into text mode through the toggle stub. */
const setText = async (wrapper: ReturnType<typeof mount>) => {
  wrapper.findComponent({ name: 'QBtnToggle' }).vm.$emit('update:modelValue', 'text');
  await wrapper.vm.$nextTick();
};

describe('SizeInput.vue', () => {
  it('defaults to chips mode and adds a label spec when a chip is toggled', async () => {
    const wrapper = mount(SizeInput, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });

    expect(wrapper.findAll('.stub-chip').length).toBeGreaterThan(5);
    await wrapper.findAll('.stub-chip')[0]!.trigger('click');
    const emitted = wrapper.emitted('update:modelValue')?.at(-1)?.[0] as SizeSpec[];
    expect(emitted[0]).toMatchObject({ kind: 'label' });
  });

  it('text mode parses a range into a range spec', async () => {
    const wrapper = mount(SizeInput, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });

    await setText(wrapper);
    await wrapper.find('input.stub-input').setValue('56-68');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { kind: 'range', from: '56', to: '68', step: null, group: null },
    ]);
  });

  it('keeps the running draft while the user is typing', async () => {
    const wrapper = mount(SizeInput, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });
    await setText(wrapper);

    const input = wrapper.find('input.stub-input');
    await input.setValue('56-');
    expect(input.attributes('value')).toBe('56-');
    // Still the draft after another keystroke (never rewritten to empty).
    await input.setValue('56-104,');
    expect(wrapper.find('input.stub-input').attributes('value')).toBe('56-104,');
  });

  it('emits update:invalid for a broken draft and does not persist it', async () => {
    const wrapper = mount(SizeInput, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });
    await setText(wrapper);

    await wrapper.find('input.stub-input').setValue('104-56');
    expect(wrapper.emitted('update:invalid')?.at(-1)?.[0]).toBe(true);
    // The invalid draft must not overwrite the model.
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
  });

  it('text mode notes when the step series excludes the range end', async () => {
    const wrapper = mount(SizeInput, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });

    await setText(wrapper);
    await wrapper.find('input.stub-input').setValue('56-172/6');
    expect(wrapper.text()).toContain('172');
    expect(wrapper.text()).toContain('nicht in der Schrittfolge');
  });

  it('switching modes preserves both a label and a range (lossless)', async () => {
    const mixed: SizeSpec[] = [
      { kind: 'label', value: 'M', group: null },
      { kind: 'range', from: '56', to: '104', step: null, group: 'kids' },
    ];
    const wrapper = mount(SizeInput, {
      props: { modelValue: mixed },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('M');
    expect(wrapper.text()).toContain('56–104');
    expect(wrapper.text()).toContain('Bereiche werden im Modus');

    await setText(wrapper);
    expect(wrapper.find('input.stub-input').attributes('value')).toBe('M, K56-104');
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
  });

  it('readonly shows all sizes as chips (labels + range-expanded) and no controls', () => {
    const wrapper = mount(SizeInput, {
      props: {
        modelValue: [
          { kind: 'label', value: 'M', group: null },
          { kind: 'range', from: '110', to: '116', step: 6, group: null },
        ] as SizeSpec[],
        readonly: true,
      },
      global: globalStubs,
    });

    expect(wrapper.find('.stub-toggle').exists()).toBe(false);
    expect(wrapper.find('input.stub-input').exists()).toBe(false);
    const chips = wrapper.findAll('.stub-chip').map((c) => c.text());
    expect(chips).toEqual(expect.arrayContaining(['M', '110', '116']));
  });

  it('readonly shows a grouped range under its heading', () => {
    const wrapper = mount(SizeInput, {
      props: {
        modelValue: [{ kind: 'range', from: '50', to: '62', step: 6, group: 'kids' }] as SizeSpec[],
        readonly: true,
      },
      global: globalStubs,
    });

    expect(wrapper.text()).toContain('Kinder');
    expect(wrapper.findAll('.stub-chip').map((c) => c.text())).toEqual(['50', '56', '62']);
  });
});
