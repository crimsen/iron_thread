/**
 * Tests für die Pattern-Modelle (src/components/patterns/models.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect, beforeEach, vi } from 'vitest';
import { ref } from 'vue';
import { setActivePinia, createPinia } from 'pinia';
import {
  schema,
  emptyPattern,
  emitCancel,
  emitSave,
  emitDelete,
} from 'src/components/patterns/models';
import type { Pattern } from 'src/types/extendedPattern';

vi.mock('src/api/pattern', () => ({
  patternApi: { getAll: vi.fn(), save: vi.fn(), deletePattern: vi.fn() },
}));
vi.mock('@tauri-apps/plugin-log', () => ({ debug: vi.fn(), error: vi.fn(), info: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), convertFileSrc: vi.fn() }));

describe('Pattern Models', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it('schema enthält die Pattern-Formularfelder', () => {
    expect(schema).toHaveLength(8);
    const keys = schema.map((f) => f.key);
    expect(keys).toContain('filePaths');
    expect(keys).toContain('sizes');
    expect(keys).toContain('categories');
    expect(keys).toContain('notes');
    expect(keys).toContain('projects');
  });

  it('emptyPattern hat sinnvolle Standardwerte', () => {
    expect(emptyPattern.id).toBe('');
    expect(emptyPattern.name).toBeNull();
    expect(emptyPattern.sizes).toEqual([]);
    expect(emptyPattern.notes).toBeNull();
    expect(emptyPattern.projects).toEqual([]);
    expect(emptyPattern.filePaths).toEqual([]);
  });

  it('emitCancel setzt modifyPattern und showDialog zurück', () => {
    const modifyPattern = ref<Pattern | undefined>(emptyPattern);
    const showDialog = ref(true);
    emitCancel(modifyPattern, showDialog);
    expect(modifyPattern.value).toBeUndefined();
    expect(showDialog.value).toBe(false);
  });

  it('emitSave speichert über patternStore und schließt den Dialog', async () => {
    const { patternApi } = await import('src/api/pattern');
    const saved: Pattern = { ...emptyPattern, id: '1', name: 'Test' };
    vi.mocked(patternApi.save).mockResolvedValue(saved);

    const showDialog = ref(true);
    await emitSave(saved, showDialog);

    expect(patternApi.save).toHaveBeenCalledWith(saved);
    expect(showDialog.value).toBe(false);
  });

  it('emitDelete löscht über patternStore', async () => {
    const { patternApi } = await import('src/api/pattern');
    vi.mocked(patternApi.deletePattern).mockResolvedValue('1');
    const target: Pattern = { ...emptyPattern, id: '1' };

    await emitDelete(target);

    expect(patternApi.deletePattern).toHaveBeenCalledWith(target);
  });
});
