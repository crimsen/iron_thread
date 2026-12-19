/**
 * Tests für die i18n-Ressourcen (src/i18n).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import messages from 'src/i18n';
import de from 'src/i18n/de';
import enUS from 'src/i18n/en-US';

describe('i18n messages', () => {
  it('enthält Deutsch als Standard- und Englisch als Zweitsprache', () => {
    expect(messages.de).toBe(de);
    expect(messages['en-US']).toBe(enUS);
  });

  it('de und en-US definieren dieselben Schlüssel', () => {
    const keys = (obj: Record<string, unknown>, prefix = ''): string[] =>
      Object.entries(obj).flatMap(([k, v]) => {
        const key = prefix ? `${prefix}.${k}` : k;
        return v && typeof v === 'object' ? keys(v as Record<string, unknown>, key) : [key];
      });
    expect(keys(de).sort()).toEqual(keys(enUS).sort());
  });

  it('enthält die wichtigsten Navigations-Texte', () => {
    expect(de.nav.fabrics).toBe('Stoffe');
    expect(de.nav.patterns).toBe('Schnittmuster');
  });
});
