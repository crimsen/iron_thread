/**
 * Tests für das defineDefaults-Boot-File (src/boot/defineDefaults.ts).
 *
 * Prüft, dass die Quasar-Komponenten-Defaults (outlined/dense/stackLabel)
 * gesetzt werden. `quasar` wird gemockt, damit die echten Komponenten nicht
 * geladen werden müssen.
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, vi } from 'vitest';

vi.mock('quasar', () => ({
  QInput: { props: { outlined: Boolean, dense: Boolean, stackLabel: Boolean } },
  QSelect: { props: { outlined: Boolean, dense: Boolean, stackLabel: Boolean } },
  QFile: { props: { outlined: Boolean, dense: Boolean, stackLabel: Boolean } },
}));

import boot from 'src/boot/defineDefaults';
import { QInput, QSelect, QFile } from 'quasar';

describe('defineDefaults boot', () => {
  it('setzt outlined/dense/stackLabel als Default für Input-Komponenten', () => {
    boot({} as never);

    for (const component of [QInput, QSelect, QFile]) {
      const props = component.props as Record<string, { default: unknown }>;
      expect(props.outlined!.default).toBe(true);
      expect(props.dense!.default).toBe(true);
      expect(props.stackLabel!.default).toBe(true);
    }
  });
});
