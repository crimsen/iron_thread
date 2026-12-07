/**
 * Sanity test for the generated dependency list (scripts/generate-licenses.mjs).
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect } from 'vitest';
import { dependencies } from 'src/data/dependencies';

describe('dependencies data', () => {
  it('enthält npm- und cargo-Pakete mit Name, Version und Lizenz', () => {
    expect(dependencies.length).toBeGreaterThan(0);
    expect(dependencies.some((d) => d.ecosystem === 'npm')).toBe(true);
    expect(dependencies.some((d) => d.ecosystem === 'cargo')).toBe(true);
    for (const dep of dependencies) {
      expect(dep.name).toBeTruthy();
      expect(dep.version).toBeTruthy();
      expect(dep.license).toBeTruthy();
    }
  });
});
