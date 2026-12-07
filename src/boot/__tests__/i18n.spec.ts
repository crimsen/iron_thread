/**
 * Tests für das i18n-Boot-File (src/boot/i18n.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';
import boot from 'src/boot/i18n';

describe('i18n boot', () => {
  it('registriert eine i18n-Instanz mit Deutsch als Standard beim App-Objekt', () => {
    const app = { use: vi.fn() };

    boot({ app } as never);

    expect(app.use).toHaveBeenCalledTimes(1);
    const i18n = app.use.mock.calls[0]![0] as {
      global: { locale: { value: string }; fallbackLocale: { value: string } };
    };
    expect(i18n.global.locale.value).toBe('de');
    expect(i18n.global.fallbackLocale.value).toBe('en-US');
  });
});
