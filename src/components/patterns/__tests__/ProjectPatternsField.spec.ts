/**
 * Tests for ProjectPatternsField.vue (pattern multi-select + per-pattern size dialog).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import ProjectPatternsField from 'src/components/patterns/ProjectPatternsField.vue';
import type { PatternForProject } from 'src/types/extendenProject';

vi.mock('src/api/pattern', () => ({
  patternApi: {
    getAll: vi.fn().mockResolvedValue([
      {
        id: '1',
        name: 'Kleid',
        designer: 'Anna',
        price: null,
        projects: [],
        sizes: [{ kind: 'range', from: '50', to: '62', step: 6, group: 'kids' }],
        filePaths: [],
      },
      {
        id: '2',
        name: 'Hose',
        designer: 'Ben',
        price: null,
        projects: [],
        sizes: [{ kind: 'label', value: '32', group: 'women' }],
        filePaths: [],
      },
      {
        // Two same-valued sizes under different groups → two distinct chips.
        id: '3',
        name: 'Doppel',
        designer: null,
        price: null,
        projects: [],
        sizes: [
          { kind: 'label', value: '50', group: 'men' },
          { kind: 'label', value: '50', group: 'women' },
        ],
        filePaths: [],
      },
      {
        // No specs → only a custom size is possible.
        id: '4',
        name: 'Leer',
        designer: null,
        price: null,
        projects: [],
        sizes: [],
        filePaths: [],
      },
    ]),
    save: vi.fn(),
    deletePattern: vi.fn(),
  },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));

const stubs = {
  'q-select': {
    name: 'QSelect',
    props: ['options', 'modelValue'],
    emits: ['filter', 'update:modelValue'],
    template: '<div class="stub-select" :data-count="options ? options.length : 0" />',
  },
  'q-chip': {
    template:
      '<span class="stub-chip" :aria-checked="ariaChecked" :data-checked="ariaChecked" @click="$attrs.onClick"><slot /></span>',
    props: ['removable', 'ariaChecked'],
  },
  'q-item': { template: '<div class="stub-item"><slot /></div>' },
  'q-item-section': { template: '<div class="stub-section"><slot /></div>' },
  'q-item-label': { template: '<div class="stub-label"><slot /></div>' },
  'q-dialog': {
    props: ['modelValue'],
    emits: ['update:modelValue'],
    template: '<div v-if="modelValue" class="stub-dialog"><slot /></div>',
  },
  'q-card': { template: '<div class="stub-card"><slot /></div>' },
  'q-card-section': { template: '<div class="stub-card-section"><slot /></div>' },
  'q-card-actions': { template: '<div class="stub-card-actions"><slot /></div>' },
  // Plain button: the fallthrough @click listener fires on click.
  'q-btn': {
    template: '<button class="stub-btn"><slot />{{ label }}</button>',
    props: ['label'],
  },
  'q-input': {
    template:
      '<input class="stub-input" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    props: ['modelValue', 'label', 'placeholder'],
    emits: ['update:modelValue'],
  },
};

function flushPromises() {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

/** Mount with a preset selection and wait for the pattern store to load. */
async function mountSelected(selected: PatternForProject[], readonly = false) {
  const wrapper = mount(ProjectPatternsField, {
    props: { modelValue: selected, readonly },
    global: { stubs },
  });
  await flushPromises();
  await wrapper.vm.$nextTick();
  return wrapper;
}

/** Click a button by its label. */
const clickButton = async (wrapper: ReturnType<typeof mount>, label: string) => {
  const btn = wrapper.findAll('.stub-btn').find((b) => b.text() === label)!;
  await btn.trigger('click');
  await wrapper.vm.$nextTick();
};

describe('ProjectPatternsField.vue', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('loads patterns and passes them as options', async () => {
    const wrapper = await mountSelected([]);
    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('4');
  });

  it('filters patterns by name or designer', async () => {
    const wrapper = await mountSelected([]);
    wrapper.findComponent({ name: 'QSelect' }).vm.$emit('filter', 'Ben', (cb: () => void) => cb());
    await wrapper.vm.$nextTick();
    expect(wrapper.find('.stub-select').attributes('data-count')).toBe('1');
  });

  it('edit row shows "—" when unset and the chosen chip when set, with the button', async () => {
    const unset = await mountSelected([{ patternId: '1', size: null }]);
    expect(unset.text()).toContain('—');
    expect(unset.text()).toContain('Größe wählen');
    expect(unset.find('[role="radiogroup"]').exists()).toBe(false);

    const set = await mountSelected([{ patternId: '1', size: 'kids:56' }]);
    const rowChips = set.findAll('.stub-chip').map((c) => c.text());
    expect(rowChips).toContain('56');
    expect(set.text()).toContain('Größe wählen');
  });

  it('opening the dialog, tapping a chip, then OK sets the group-qualified token', async () => {
    const wrapper = await mountSelected([{ patternId: '1', size: null }]);
    await clickButton(wrapper, 'Größe wählen');

    // Dialog is open with the kids range expanded into grouped chips.
    expect(wrapper.text()).toContain('Kinder');
    const chips = wrapper.findAll('[role="radiogroup"] .stub-chip');
    expect(chips.map((c) => c.text())).toEqual(['50', '56', '62']);

    await chips[1]!.trigger('click');
    await clickButton(wrapper, 'Speichern');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { patternId: '1', size: 'kids:56' },
    ]);
  });

  it('tapping the already-selected chip clears the draft and saving sets null', async () => {
    const wrapper = await mountSelected([{ patternId: '1', size: 'kids:56' }]);
    await clickButton(wrapper, 'Größe wählen');
    const chip = wrapper.findAll('[role="radiogroup"] .stub-chip').find((c) => c.text() === '56')!;
    expect(chip.attributes('data-checked')).toBe('true');
    // Tapping the chosen chip again clears it in the draft.
    await chip.trigger('click');
    await wrapper.vm.$nextTick();
    expect(
      wrapper
        .findAll('[role="radiogroup"] .stub-chip')
        .find((c) => c.text() === '56')!
        .attributes('data-checked'),
    ).toBe('false');
    await clickButton(wrapper, 'Speichern');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { patternId: '1', size: null },
    ]);
  });

  it('Cancel leaves the size unchanged', async () => {
    const wrapper = await mountSelected([{ patternId: '1', size: 'kids:56' }]);
    await clickButton(wrapper, 'Größe wählen');
    await wrapper.findAll('[role="radiogroup"] .stub-chip')[0]!.trigger('click');
    await clickButton(wrapper, 'Abbrechen');
    expect(wrapper.emitted('update:modelValue')).toBeUndefined();
  });

  it('yields two distinct chips for the same value under different groups', async () => {
    const wrapper = await mountSelected([{ patternId: '3', size: null }]);
    await clickButton(wrapper, 'Größe wählen');
    const chips = wrapper.findAll('[role="radiogroup"] .stub-chip');
    expect(chips.map((c) => c.text())).toEqual(['50', '50']);

    await chips[0]!.trigger('click');
    await clickButton(wrapper, 'Speichern');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { patternId: '3', size: 'men:50' },
    ]);
  });

  it('entering a custom size and OK sets a group-less token', async () => {
    const wrapper = await mountSelected([{ patternId: '4', size: null }]);
    await clickButton(wrapper, 'Größe wählen');
    // No specs → only the custom input is available.
    expect(wrapper.text()).toContain('Keine Größen angegeben');
    await wrapper.find('input.stub-input').setValue('  Sondergröße  ');
    await clickButton(wrapper, 'Speichern');
    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toEqual([
      { patternId: '4', size: 'Sondergröße' },
    ]);
  });

  it('read-only shows the chosen chip with its heading and no button', async () => {
    const wrapper = await mountSelected([{ patternId: '2', size: 'women:32' }], true);
    expect(wrapper.text()).toContain('Damen');
    expect(wrapper.text()).toContain('32');
    expect(wrapper.text()).not.toContain('Größe wählen');
    expect(wrapper.find('[role="radiogroup"]').exists()).toBe(false);
  });

  it('read-only shows nothing for an unset size', async () => {
    const wrapper = await mountSelected([{ patternId: '1', size: null }], true);
    expect(wrapper.findAll('.stub-chip')).toHaveLength(0);
    expect(wrapper.text()).not.toContain('Größe wählen');
  });
});
