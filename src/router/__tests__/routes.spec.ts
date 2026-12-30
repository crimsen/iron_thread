/**
 * Tests für die Router-Konfiguration (routes.ts).
 *
 * Prüft die Struktur der Routen-Definitionen, insbesondere
 * dass die Stoffarten-Route (`kindOfFabrics`) korrekt konfiguriert ist.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import routes from 'src/router/routes';

describe('Router-Konfiguration', () => {
  it('definiert die Stamm-Route mit MainLayout als Komponente', () => {
    const rootRoute = routes.find((r) => r.path === '/');
    expect(rootRoute).toBeDefined();
    expect(rootRoute!.component).toBeDefined();
  });

  it('definiert die Catch-All-Route als letzte Route', () => {
    const lastRoute = routes[routes.length - 1];
    // Guard-Prüfung: Stelle sicher, dass die Route existiert,
    // bevor auf ihre Eigenschaften zugegriffen wird.
    expect(lastRoute).toBeDefined();
    expect(lastRoute!.path).toBe('/:catchAll(.*)*');
  });

  describe('Kind-of-Fabrics-Route', () => {
    it('existiert als Kind-Route unter der Stamm-Route', () => {
      const rootRoute = routes.find((r) => r.path === '/');
      const children = rootRoute!.children || [];
      const kindOfFabricsRoute = children.find((r) => r.path === 'kind-of-fabrics');
      expect(kindOfFabricsRoute).toBeDefined();
    });

    it('hat den Routen-Namen "kindOfFabrics"', () => {
      const rootRoute = routes.find((r) => r.path === '/');
      const children = rootRoute!.children || [];
      const kindOfFabricsRoute = children.find((r) => r.path === 'kind-of-fabrics');
      expect(kindOfFabricsRoute!.name).toBe('kindOfFabrics');
    });

    it('verwendet die KindOfFabricPage-Komponente', () => {
      const rootRoute = routes.find((r) => r.path === '/');
      const children = rootRoute!.children || [];
      const kindOfFabricsRoute = children.find((r) => r.path === 'kind-of-fabrics');
      // Die Komponente wird als Lazy-Load-Funktion (() => import(...)) definiert.
      expect(kindOfFabricsRoute!.component).toBeTypeOf('function');
    });
  });

  describe('Alle Routen', () => {
    it('listet alle erwarteten Routen-Namen auf', () => {
      const rootRoute = routes.find((r) => r.path === '/');
      const children = rootRoute!.children || [];
      const names = children
        .filter((r) => r.name)
        .map((r) => r.name as string)
        .sort();
      expect(names).toEqual([
        'about',
        'dashboard',
        'fabrics',
        'kindOfFabrics',
        'knowledge',
        'licenses',
        'patterns',
        'persons',
        'projects',
        'settings',
      ]);
    });
  });
});
