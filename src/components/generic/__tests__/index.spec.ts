/**
 * Tests für den Barrel-Export der generischen Komponenten (src/components/generic/index.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import { LoadingSpinner, LoadingOverlay } from 'src/components/generic';

describe('components/generic index', () => {
  it('exportiert LoadingSpinner und LoadingOverlay', () => {
    expect(LoadingSpinner).toBeDefined();
    expect(LoadingOverlay).toBeDefined();
  });
});
