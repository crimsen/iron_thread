/**
 * Tests for SizeChips.vue (label-spec chip editor).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import SizeChips from 'src/components/patterns/SizeChips.vue';
import type { SizeSpec } from 'src/components/patterns/sizes';

const globalStubs = {
  stubs: {
    // Keep the click listener on the root so @click handlers fire.
    'q-chip': {
      template:
        '<span class="stub-chip" :aria-pressed="ariaPressed" :data-pressed="ariaPressed"><slot /></span>',
      props: ['clickable', 'dense', 'removable', 'ariaPressed', 'ariaDisabled'],
      emits: ['remove'],
    },
    'q-input': {
      template:
        '<input class="stub-input" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
      props: ['modelValue', 'placeholder'],
      emits: ['update:modelValue'],
    },
    'q-btn': {
      template: '<button class="stub-btn"><slot />{{ label }}</button>',
      props: ['label', 'icon'],
    },
  },
};

describe('SizeChips.vue', () => {
  it('toggles a group value in and back out, feeding each emit back as the prop', async () => {
    const wrapper = mount(SizeChips, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });

    await wrapper.findAll('.stub-chip')[0]!.trigger('click');
    const added = wrapper.emitted('update:modelValue') ?? [];
    expect(added).toHaveLength(1); // exactly one emit, no double
    const first = added[0]![0] as SizeSpec[];
    expect(first[0]).toMatchObject({ kind: 'label', group: 'kids' });

    // Feed the emitted value back as the prop, then toggle the same chip off.
    await wrapper.setProps({ modelValue: first });
    await wrapper.findAll('.stub-chip')[0]!.trigger('click');
    const all = wrapper.emitted('update:modelValue') ?? [];
    expect(all).toHaveLength(2); // still exactly one emit per click
    expect(all[1]![0]).toEqual([]);
  });

  it('marks a selected chip with aria-pressed', async () => {
    const wrapper = mount(SizeChips, {
      props: { modelValue: [{ kind: 'label', value: '50', group: 'kids' }] as SizeSpec[] },
      global: globalStubs,
    });
    expect(wrapper.findAll('.stub-chip')[0]!.attributes('data-pressed')).toBe('true');
  });

  it('shows a range-covered value as selected and does not double-add it', async () => {
    const wrapper = mount(SizeChips, {
      props: {
        modelValue: [{ kind: 'range', from: '50', to: '62', step: 6, group: 'kids' }] as SizeSpec[],
      },
      global: globalStubs,
    });

    // The first chip ("50", kids) is covered by the range → selected.
    expect(wrapper.findAll('.stub-chip')[0]!.attributes('data-pressed')).toBe('true');
    await wrapper.findAll('.stub-chip')[0]!.trigger('click');
    // Clicking a covered value is a no-op (no emit).
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
  });

  it('adds a trimmed, de-duplicated custom size as an ungrouped label', async () => {
    const wrapper = mount(SizeChips, {
      props: { modelValue: [] as SizeSpec[] },
      global: globalStubs,
    });

    const input = wrapper.find('input.stub-input');
    await input.setValue('  Custom 42  ');
    await wrapper.find('button.stub-btn').trigger('click');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { kind: 'label', value: 'Custom 42', group: null },
    ]);

    // Adding the same value again is a no-op (de-duplicated).
    await input.setValue('Custom 42');
    await wrapper.find('button.stub-btn').trigger('click');
    expect(wrapper.emitted('update:modelValue')).toHaveLength(1);
  });
});
