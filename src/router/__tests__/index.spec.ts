/**
 * Tests für die Router-Instanziierung (src/router/index.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import type { Router } from 'vue-router';
import createRouter from 'src/router/index';

// defineRouter() liefert die Factory selbst; zur Laufzeit synchron, per Quasar normalisiert.
const build = () => (createRouter as unknown as () => Router)();

describe('router', () => {
  it('erstellt einen Router mit den definierten Routen', () => {
    const router = build();
    expect(router.getRoutes().length).toBeGreaterThan(0);
  });

  it('enthält eine Route für die Fabric-Liste', () => {
    const router = build();
    const paths = router.getRoutes().map((r) => r.path);
    expect(paths).toContain('/fabrics');
  });
});
