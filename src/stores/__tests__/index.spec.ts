/**
 * Tests für die Pinia-Store-Instanziierung (src/stores/index.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import type { Pinia } from 'pinia';
import createStore from 'src/stores/index';

// defineStore() liefert die Factory selbst; zur Laufzeit synchron.
const build = () => (createStore as unknown as () => Pinia)();

describe('stores createStore', () => {
  it('gibt eine Pinia-Instanz zurück', () => {
    const pinia = build();
    expect(pinia).toBeDefined();
    expect(typeof pinia.install).toBe('function');
  });
});
