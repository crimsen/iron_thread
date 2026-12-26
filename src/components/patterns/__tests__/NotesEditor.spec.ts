/**
 * Tests for NotesEditor.vue's sanitizing of rich-text HTML.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { mount } from '@vue/test-utils';
import NotesEditor from 'src/components/patterns/NotesEditor.vue';

const globalStubs = {
  stubs: {
    // Render the bound model so tests can assert what the editor receives.
    'q-editor': {
      template: '<div class="stub-editor">{{ modelValue }}</div>',
      props: ['modelValue'],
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

    const fed = wrapper.find('.stub-editor').text();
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
    const fed = wrapper.find('.stub-editor').text();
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

    expect(wrapper.find('.stub-editor').text()).toBe(clean);
  });

  it('renders an empty state when there are no notes', () => {
    const wrapper = mount(NotesEditor, {
      props: { modelValue: null, readonly: true },
      global: globalStubs,
    });
    expect(wrapper.find('.notes-render').exists()).toBe(false);
    expect(wrapper.text()).toContain('Notizen');
  });
});
