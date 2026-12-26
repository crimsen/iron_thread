/**
 * Tests for NotesEditor.vue: sanitizing of rich-text HTML (read-only + editor)
 * and the maximized fullscreen dialog.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import { nextTick } from 'vue';
import NotesEditor from 'src/components/generic/NotesEditor.vue';

const globalStubs = {
  stubs: {
    // Render the bound model so tests can assert what an editor receives, expose
    // the toolbar (flat string names) and allow emitting new content.
    'q-editor': {
      name: 'q-editor',
      template: [
        '<div class="stub-editor">',
        '<span class="stub-toolbar">{{ toolbarNames }}</span>',
        '<span class="stub-model">{{ modelValue }}</span>',
        '<button class="stub-type-btn" @click="$emit(\'update:modelValue\', \'typed\')">',
        '</button>',
        '</div>',
      ].join(''),
      props: ['modelValue', 'toolbar', 'destinations', 'definitions'],
      emits: ['update:modelValue'],
      setup(props: { toolbar?: unknown[] }) {
        // Flatten the QEditor toolbar structure to string entry names.
        const names: string[] = [];
        const walk = (entries: unknown[]) => {
          for (const e of entries) {
            if (typeof e === 'string') names.push(e);
            else if (Array.isArray(e)) walk(e);
          }
        };
        walk(props.toolbar ?? []);
        return { toolbarNames: names.join(',') };
      },
    },
    // Render the dialog slot only when the model is true.
    'q-dialog': {
      name: 'q-dialog',
      template: '<div class="stub-dialog" v-if="modelValue"><slot /></div>',
      props: ['modelValue', 'maximized'],
      emits: ['update:modelValue'],
    },
    'q-card': { template: '<div class="stub-card"><slot /></div>' },
    'q-btn': {
      name: 'q-btn',
      template: '<button class="stub-btn" @click="$emit(\'click\')"><slot />{{ label }}</button>',
      props: ['label', 'icon'],
      emits: ['click'],
    },
  },
};

describe('NotesEditor.vue', () => {
  it('strips a malicious payload from the rendered HTML', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '<img src=x onerror=alert(1)>', readonly: true },
      global: globalStubs,
    });

    const html = wrapper.find('.notes-render').html();
    expect(html).not.toContain('onerror');
    expect(wrapper.find('img').exists()).toBe(false);
  });

  it('strips a malicious payload before it reaches the editor', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '<img src=x onerror=alert(1)>' },
      global: globalStubs,
    });

    const fed = wrapper.find('.stub-model').text();
    expect(fed).not.toContain('onerror');
    expect(fed).not.toContain('<img');
  });

  it('keeps allowed list structure like <ul>/<li> (read-only)', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '<b>bold</b><ul><li>item</li></ul>', readonly: true },
      global: globalStubs,
    });

    // happy-dom drops inline <b> tags (keeps the text); block structure survives.
    const html = wrapper.find('.notes-render').html();
    expect(html).toContain('bold');
    expect(html).toContain('<ul>');
    expect(html).toContain('<li>item</li>');
  });

  it('keeps normal formatting in the editor path', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '<b>x</b><ul><li>a</li></ul>' },
      global: globalStubs,
    });

    // happy-dom drops inline <b>/<strong> (keeps the text); block structure survives.
    const fed = wrapper.find('.stub-model').text();
    expect(fed).toContain('x');
    expect(fed).toContain('<ul><li>a</li></ul>');
  });

  it('leaves already-clean text unchanged (sanitize is a no-op)', () => {
    // `sanitize(clean) === clean` is what keeps normal typing/caret intact.
    // happy-dom's DOMPurify rewrites tagged markup, so assert on plain text,
    // which is identical in happy-dom and a real DOM.
    const clean = 'hello world';
    const wrapper = mount(NotesEditor, {
      props: { modelValue: clean },
      global: globalStubs,
    });

    expect(wrapper.find('.stub-model').text()).toBe(clean);
  });

  it('renders an empty state when there are no notes', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: null, readonly: true },
      global: globalStubs,
    });
    expect(wrapper.find('.notes-render').exists()).toBe(false);
    expect(wrapper.text()).toContain('Notizen');
  });

  it('has no fullscreen button in read-only mode', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: 'x', readonly: true },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);
    expect(wrapper.findAll('.stub-btn')).toHaveLength(0);
  });

  it('opens the fullscreen dialog from the button', async () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: 'hello' },
      global: globalStubs,
    });

    // Dialog hidden until the fullscreen button is tapped.
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);

    const fullscreenBtn = wrapper.findAll('.stub-btn').find((b) => b.text().includes('Vollbild'));
    await fullscreenBtn!.trigger('click');

    expect(wrapper.find('.stub-dialog').exists()).toBe(true);
    // `maximized` is passed as a bare boolean attribute → present (not undefined).
    expect(wrapper.findComponent({ name: 'q-dialog' }).props('maximized')).not.toBeUndefined();
  });

  it('binds the dialog editor to the same model', async () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: 'hello' },
      global: globalStubs,
    });

    const fullscreenBtn = wrapper.findAll('.stub-btn').find((b) => b.text().includes('Vollbild'));
    await fullscreenBtn!.trigger('click');
    await nextTick();

    // Both editors show the same (sanitized) value.
    const models = wrapper.findAll('.stub-model').map((m) => m.text());
    expect(models).toContain('hello');

    // Typing in the dialog editor updates the shared model.
    const editors = wrapper.findAllComponents({ name: 'q-editor' });
    const dialogEditor = editors[editors.length - 1]!;
    dialogEditor.vm.$emit('update:modelValue', '<b>edited</b>');
    await nextTick();

    expect(wrapper.emitted('update:modelValue')?.at(-1)?.[0]).toContain('edited');
  });

  it('closing the dialog hides it', async () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: 'hello' },
      global: globalStubs,
    });

    const fullscreenBtn = wrapper.findAll('.stub-btn').find((b) => b.text().includes('Vollbild'));
    await fullscreenBtn!.trigger('click');
    expect(wrapper.find('.stub-dialog').exists()).toBe(true);

    const closeBtn = wrapper.findAll('.stub-btn').find((b) => b.text().includes('Schließen'));
    await closeBtn!.trigger('click');
    expect(wrapper.find('.stub-dialog').exists()).toBe(false);
  });

  it('does not expose a fullscreen entry in the toolbar', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '' },
      global: globalStubs,
    });
    expect(wrapper.find('.stub-toolbar').text()).not.toContain('fullscreen');
  });

  it('heading definitions preview via app-styled htmlTip, never a real heading tag', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '' },
      global: globalStubs,
    });

    const definitions = wrapper.findComponent({ name: 'q-editor' }).props('definitions') as Record<
      string,
      { tip?: string; htmlTip?: string | null; cmd?: string; param?: string }
    >;

    // Quasar's built-in h1/h2/h3 render a real (6rem) heading in the dropdown; our
    // overrides preview the editor look via our own `.notes-h*` classes instead.
    for (const [key, tag] of [
      ['h1', 'H1'],
      ['h2', 'H2'],
      ['h3', 'H3'],
    ] as const) {
      const def = definitions[key];
      expect(def).toBeDefined();
      expect(def!.htmlTip).toContain('notes-h');
      expect(def!.htmlTip).not.toContain('<h1');
      expect(def!.htmlTip).not.toContain('<h2');
      expect(def!.htmlTip).not.toContain('<h3');
      expect(def!.tip).toBeTruthy();
      expect(def!.cmd).toBe('formatBlock');
      expect(def!.param).toBe(tag);
    }
  });

  it('has a paragraph definition and offers it in the heading menu', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: '' },
      global: globalStubs,
    });

    const definitions = wrapper.findComponent({ name: 'q-editor' }).props('definitions') as Record<
      string,
      { tip?: string; htmlTip?: string | null; cmd?: string; param?: string }
    >;

    const p = definitions.p;
    expect(p).toBeDefined();
    expect(p!.param).toBe('P');
    expect(p!.cmd).toBe('formatBlock');
    expect(p!.htmlTip).toContain('notes-h-p');

    // The heading toolbar entry's options include the paragraph option.
    const toolbar = wrapper.findComponent({ name: 'q-editor' }).props('toolbar') as unknown[];
    const heading = (toolbar[2] as { options?: string[] }[])[0];
    expect(heading?.options).toContain('p');
  });
});
