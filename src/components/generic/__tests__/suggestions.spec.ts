/**
 * Tests für die Vorschlags-Helfer (src/components/generic/suggestions.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, expect, it } from 'vitest';
import {
  MAX_SUGGESTIONS,
  distinctSorted,
  filterSuggestions,
} from 'src/components/generic/suggestions';

describe('distinctSorted', () => {
  it('trimmt und verwirft leere Werte', () => {
    expect(distinctSorted([' a ', '', null, undefined, '  '])).toEqual(['a']);
  });

  it('dedupliziert ohne Rücksicht auf Groß-/Kleinschreibung (erste Schreibweise bleibt)', () => {
    expect(distinctSorted(['Müller', 'müller', 'MÜLLER'])).toEqual(['Müller']);
  });

  it('sortiert alphabetisch', () => {
    expect(distinctSorted(['beta', 'alpha', 'gamma'])).toEqual(['alpha', 'beta', 'gamma']);
  });
});

describe('filterSuggestions', () => {
  const options = ['Alpha', 'Beta', 'Delta', 'Gamma'];

  it('filtert case-insensitiv nach Teilstring', () => {
    expect(filterSuggestions(options, 'TA')).toEqual(['Beta', 'Delta']);
  });

  it('gibt ohne Eingabe alle (begrenzt) zurück', () => {
    expect(filterSuggestions(options, '')).toEqual(options);
  });

  it('begrenzt die Anzahl der Vorschläge', () => {
    const many = Array.from({ length: 20 }, (_, i) => `item-${i}`);
    expect(filterSuggestions(many, '')).toHaveLength(MAX_SUGGESTIONS);
  });

  it('liefert bei fehlender Übereinstimmung eine leere Liste', () => {
    expect(filterSuggestions(options, 'zzz')).toEqual([]);
  });
});
