/**
 * Tests für die Typdefinitionen (src/components/generic/genericType.ts).
 *
 * Die Datei enthält ausschließlich Typen und erzeugt daher keine Laufzeit-Exports.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import * as genericType from 'src/components/generic/genericType';

describe('genericType', () => {
  it('stellt ausschließlich Typen bereit (keine Laufzeit-Exports)', () => {
    expect(Object.keys(genericType)).toHaveLength(0);
  });
});
