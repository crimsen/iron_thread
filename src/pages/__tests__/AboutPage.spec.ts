import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import type * as Quasar from 'quasar';
import AboutPage from 'src/pages/AboutPage.vue';

const { openUrl, notify } = vi.hoisted(() => ({ openUrl: vi.fn(), notify: vi.fn() }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl }));
vi.mock('quasar', async (importOriginal) => ({
  ...(await importOriginal<typeof Quasar>()),
  Notify: { create: notify },
}));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: vi.fn().mockResolvedValue('1.0.0') }));

const stubs = {
  'q-page': { template: '<main><slot /></main>' },
  'q-card': { template: '<section><slot /></section>' },
  'q-list': { template: '<div><slot /></div>' },
  'q-item': { template: '<div><slot /></div>' },
  'q-item-section': { template: '<div><slot /></div>' },
  'q-item-label': { template: '<span><slot /></span>' },
  'q-icon': true,
  'q-expansion-item': { template: '<div><slot /></div>' },
  'q-btn': {
    props: ['label', 'icon'],
    template: '<button class="stub-btn" :data-test="label">{{ label }}</button>',
  },
};

describe('AboutPage external links', () => {
  beforeEach(() => {
    openUrl.mockReset().mockResolvedValue(undefined);
    notify.mockReset();
  });

  it('opens the privacy and public support pages', async () => {
    const wrapper = mount(AboutPage, { global: { stubs } });
    await wrapper.get('[data-test="Datenschutz"]').trigger('click');
    await wrapper.get('[data-test="Hilfe & Rückmeldung"]').trigger('click');
    expect(openUrl).toHaveBeenNthCalledWith(
      1,
      'https://crimsen.github.io/iron_thread/privacy.html',
    );
    expect(openUrl).toHaveBeenNthCalledWith(2, 'https://github.com/crimsen/iron_thread/issues');
  });

  it('shows a message if the system cannot open a link', async () => {
    openUrl.mockRejectedValueOnce(new Error('blocked'));
    const wrapper = mount(AboutPage, { global: { stubs } });
    await wrapper.get('[data-test="Datenschutz"]').trigger('click');
    await flushPromises();
    expect(notify).toHaveBeenCalledWith(expect.objectContaining({ type: 'negative' }));
  });
});
