/**
 * Tests for the pattern size helpers (src/components/patterns/sizes.ts).
 *
 * @vitest-environment happy-dom
 */

import { describe, it, expect } from 'vitest';
import {
  defaultStep,
  describeRange,
  expandSizes,
  formatSizes,
  groupedSizes,
  isExpandable,
  ONE_SIZE,
  parseSizeInput,
  parseSizeToken,
  sizeGroups,
  sizeToken,
  specsToText,
  type SizeSpec,
} from 'src/components/patterns/sizes';

/** Range spec helper with no group, to keep the tests terse. */
const r = (
  from: string,
  to: string,
  step: number | null = null,
): Extract<SizeSpec, { kind: 'range' }> => ({ kind: 'range', from, to, step, group: null });

/** Label spec helper with no group. */
const l = (value: string): SizeSpec => ({ kind: 'label', value, group: null });

describe('sizeGroups', () => {
  it('offers the expected numeric ranges', () => {
    const kids = sizeGroups.find((g) => g.id === 'kids')!;
    expect(kids.values[0]).toBe('50');
    expect(kids.values[kids.values.length - 1]).toBe('176');
    const women = sizeGroups.find((g) => g.id === 'women')!;
    expect(women.values).toContain('36');
    expect(women.step).toBe(2);
  });
});

describe('parseSizeInput', () => {
  it('parses a plain numeric range', () => {
    expect(parseSizeInput('56-104')).toEqual({ specs: [r('56', '104')], errors: [] });
  });

  it('parses a range with an explicit step suffix', () => {
    expect(parseSizeInput('56-104/6')).toEqual({ specs: [r('56', '104', 6)], errors: [] });
  });

  it('parses "von 32 bis 50"', () => {
    expect(parseSizeInput('von 32 bis 50')).toEqual({ specs: [r('32', '50')], errors: [] });
  });

  it('normalizes an en dash to a hyphen', () => {
    expect(parseSizeInput('32–50')).toEqual({ specs: [r('32', '50')], errors: [] });
  });

  it('parses letter ranges', () => {
    expect(parseSizeInput('XS-XL')).toEqual({ specs: [r('XS', 'XL')], errors: [] });
  });

  it('parses mixed ranges, letters and numbers, split on commas and "und"', () => {
    expect(parseSizeInput('56-104, 110-164, M, 74')).toEqual({
      specs: [r('56', '104'), r('110', '164'), l('M'), l('74')],
      errors: [],
    });
    expect(parseSizeInput('32 und 34').specs).toEqual([l('32'), l('34')]);
  });

  it('reports a reversed numeric range as an error but keeps valid tokens', () => {
    const result = parseSizeInput('104-56, 74');
    expect(result.errors).toEqual(['104-56']);
    expect(result.specs).toEqual([l('74')]);
  });

  it('reports a malformed token as an error', () => {
    const result = parseSizeInput('abc-');
    expect(result.errors).toEqual(['abc-']);
    expect(result.specs).toEqual([]);
  });

  it('parses "One Size" as a label', () => {
    expect(parseSizeInput('One Size')).toEqual({ specs: [l('One Size')], errors: [] });
  });
});

describe('parseSizeInput with a group prefix', () => {
  it('parses single-letter women prefixes D and W', () => {
    expect(parseSizeInput('D32-50')).toEqual({
      specs: [{ kind: 'range', from: '32', to: '50', step: null, group: 'women' }],
      errors: [],
    });
    expect(parseSizeInput('W32-50')).toEqual({
      specs: [{ kind: 'range', from: '32', to: '50', step: null, group: 'women' }],
      errors: [],
    });
  });

  it('parses the men prefix H and group-only M before a size', () => {
    expect(parseSizeInput('H46-62')).toEqual({
      specs: [{ kind: 'range', from: '46', to: '62', step: null, group: 'men' }],
      errors: [],
    });
    expect(parseSizeInput('M50')).toEqual({
      specs: [{ kind: 'label', value: '50', group: 'men' }],
      errors: [],
    });
  });

  it('keeps a bare M as the label "M" (Medium)', () => {
    expect(parseSizeInput('M')).toEqual({ specs: [l('M')], errors: [] });
  });

  it('parses kids prefixes K and C', () => {
    expect(parseSizeInput('K56-104')).toEqual({
      specs: [{ kind: 'range', from: '56', to: '104', step: null, group: 'kids' }],
      errors: [],
    });
    expect(parseSizeInput('C98')).toEqual({
      specs: [{ kind: 'label', value: '98', group: 'kids' }],
      errors: [],
    });
  });

  it('parses the full-word prefixes with a separating space', () => {
    expect(parseSizeInput('Kinder 56-104')).toEqual({
      specs: [{ kind: 'range', from: '56', to: '104', step: null, group: 'kids' }],
      errors: [],
    });
    expect(parseSizeInput('Damen 32 bis 50')).toEqual({
      specs: [{ kind: 'range', from: '32', to: '50', step: null, group: 'women' }],
      errors: [],
    });
  });

  it('parses the English word aliases Children and Male', () => {
    expect(parseSizeInput('Children 98')).toEqual({
      specs: [{ kind: 'label', value: '98', group: 'kids' }],
      errors: [],
    });
    expect(parseSizeInput('Male 50')).toEqual({
      specs: [{ kind: 'label', value: '50', group: 'men' }],
      errors: [],
    });
  });

  it('requires a single prefix letter to be immediately followed by a size', () => {
    // `M50` is a men size; `M 50` (with a space) is the label M plus the label 50.
    expect(parseSizeInput('M50')).toEqual({
      specs: [{ kind: 'label', value: '50', group: 'men' }],
      errors: [],
    });
    expect(parseSizeInput('M 50')).toEqual({ specs: [l('M'), l('50')], errors: [] });
    // A letter before a non-size stays a plain label.
    expect(parseSizeInput('Custom')).toEqual({ specs: [l('Custom')], errors: [] });
  });

  it('rejects a non-positive step', () => {
    expect(parseSizeInput('56-104/0')).toEqual({ specs: [], errors: ['56-104/0'] });
  });

  it('parses a grouped range with an explicit step suffix', () => {
    // Regression: a trailing `/N` must not stop the prefix letter being recognised.
    expect(parseSizeInput('M110-162/2')).toEqual({
      specs: [{ kind: 'range', from: '110', to: '162', step: 2, group: 'men' }],
      errors: [],
    });
    expect(parseSizeInput('D32-50/2')).toEqual({
      specs: [{ kind: 'range', from: '32', to: '50', step: 2, group: 'women' }],
      errors: [],
    });
    expect(parseSizeInput('K56-104/6')).toEqual({
      specs: [{ kind: 'range', from: '56', to: '104', step: 6, group: 'kids' }],
      errors: [],
    });
  });

  it('rejects a step on a letter range', () => {
    expect(parseSizeInput('XS-XXL/2')).toEqual({ specs: [], errors: ['XS-XXL/2'] });
  });

  it('rejects a range whose expansion exceeds the cap and does not expand it', () => {
    const result = parseSizeInput('1-5000/1');
    expect(result.errors).toEqual(['1-5000/1']);
    expect(result.specs).toEqual([]);
    expect(expandSizes(result.specs)).toEqual([]);
    // A normal range still parses and expands.
    expect(parseSizeInput('56-104')).toEqual({ specs: [r('56', '104')], errors: [] });
    expect(expandSizes([r('56', '104')]).length).toBeGreaterThan(1);
  });

  it('rejects numeric endpoints that are not safe integers', () => {
    expect(parseSizeInput('1-99999999999999999999')).toEqual({
      specs: [],
      errors: ['1-99999999999999999999'],
    });
  });
});

describe('defaultStep', () => {
  it('uses 6 for the kids band', () => {
    expect(defaultStep('56', '104')).toBe(6);
  });

  it('uses 2 for women and men bands', () => {
    expect(defaultStep('32', '50')).toBe(2);
    expect(defaultStep('46', '62')).toBe(2);
  });

  it('returns null outside the bands and for non-numeric values', () => {
    expect(defaultStep('1', '10')).toBeNull();
    expect(defaultStep('XS', 'XL')).toBeNull();
  });

  it('uses the fixed group step when a group is set', () => {
    expect(defaultStep('56', '104', 'kids')).toBe(6);
    expect(defaultStep('56', '104', 'women')).toBe(2);
    // A group resolves even outside its own numeric band.
    expect(defaultStep('1', '10', 'men')).toBe(2);
  });
});

describe('expandSizes', () => {
  it('expands a numeric range with the band default step', () => {
    expect(expandSizes([r('56', '68')])).toEqual(['56', '62', '68']);
  });

  it('expands a range with an explicit step', () => {
    expect(expandSizes([r('56', '68', 6)])).toEqual(['56', '62', '68']);
  });

  it('stops at the last stepped value when the step does not divide the range', () => {
    expect(expandSizes([r('56', '70', 6)])).toEqual(['56', '62', '68']);
  });

  it('does not include a non-stepped end value (56-172/6 → …170)', () => {
    const values = expandSizes([r('56', '172', 6)]);
    expect(values[values.length - 1]).toBe('170');
    expect(values).not.toContain('172');
  });

  it('uses the group step over band inference', () => {
    expect(
      expandSizes([{ kind: 'range', from: '56', to: '68', step: null, group: 'women' }]),
    ).toEqual(['56', '58', '60', '62', '64', '66', '68']);
  });

  it('expands letter ranges over the known ordered letters', () => {
    expect(expandSizes([r('XS', 'XL')])).toEqual(['XS', 'S', 'M', 'L', 'XL']);
  });

  it('falls back to the two endpoints when no step resolves', () => {
    expect(expandSizes([r('1', '10')])).toEqual(['1', '10']);
  });

  it('passes labels through and de-duplicates preserving order', () => {
    expect(expandSizes([l('M'), l('M'), l('74')])).toEqual(['M', '74']);
  });

  it('skips a range whose expansion would exceed the cap', () => {
    const huge = r('1', '100000'); // step resolves to null → would only be endpoints, so add step
    expect(expandSizes([huge])).toEqual(['1', '100000']);
    const stepped = r('1', '100000', 1);
    expect(expandSizes([stepped])).toEqual([]);
    expect(isExpandable(stepped)).toBe(false);
    expect(isExpandable(r('1', '10', 1))).toBe(true);
  });
});

describe('sizeToken', () => {
  it('treats the stable One Size value as an ungrouped token', () => {
    expect(ONE_SIZE).toBe('One Size');
    expect(sizeToken({ group: null, value: ONE_SIZE })).toBe('One Size');
  });

  it('prefixes a group and preserves the value', () => {
    expect(sizeToken({ group: 'kids', value: '50' })).toBe('kids:50');
    expect(sizeToken({ group: null, value: 'M' })).toBe('M');
  });

  it('round-trips through parseSizeToken', () => {
    expect(parseSizeToken('women:32')).toEqual({ group: 'women', value: '32' });
    expect(parseSizeToken('M')).toEqual({ group: null, value: 'M' });
    // A value containing a colon keeps the part after the first colon.
    expect(parseSizeToken('kids:50:1')).toEqual({ group: 'kids', value: '50:1' });
  });
});

describe('expandSizes with groups', () => {
  it('keeps K50/D50/H50 distinct via their tokens', () => {
    const kids = { kind: 'label', value: '50', group: 'kids' } as const;
    const women = { kind: 'label', value: '50', group: 'women' } as const;
    // Values collapse when expanded…
    expect(expandSizes([kids, women])).toEqual(['50']);
    // …but their tokens stay distinct (identity is the token, not the value).
    expect(sizeToken(kids)).toBe('kids:50');
    expect(sizeToken(women)).toBe('women:50');
  });
});

describe('groupedSizes', () => {
  it('groups each spec under its group heading', () => {
    expect(
      groupedSizes([{ kind: 'range', from: '32', to: '36', step: null, group: 'women' }, l('M')]),
    ).toEqual([
      { group: 'women', values: ['32', '34', '36'] },
      { group: null, values: ['M'] },
    ]);
  });
});

describe('describeRange', () => {
  it('reports the step series end and whether it covers `to`', () => {
    expect(describeRange(r('56', '172', 6))).toEqual({ step: 6, lastValue: 170, coversEnd: false });
    expect(describeRange(r('56', '170', 6))).toEqual({ step: 6, lastValue: 170, coversEnd: true });
  });

  it('returns null for non-numeric ranges or no resolved step', () => {
    expect(describeRange(r('XS', 'XL'))).toBeNull();
    expect(describeRange(r('1', '10'))).toBeNull();
  });
});

describe('specsToText', () => {
  it('renders a canonical editable text', () => {
    const specs: SizeSpec[] = [r('56', '104', 6), r('110', '164'), l('M')];
    expect(specsToText(specs)).toBe('56-104/6, 110-164, M');
  });

  it('re-emits the canonical group prefix (lossless round-trip)', () => {
    expect(parseSizeInput('W32-50, M50, C98').specs).toEqual([
      { kind: 'range', from: '32', to: '50', step: null, group: 'women' },
      { kind: 'label', value: '50', group: 'men' },
      { kind: 'label', value: '98', group: 'kids' },
    ]);
    expect(specsToText(parseSizeInput('W32-50, M50, C98').specs)).toBe('D32-50, H50, K98');
    // Re-parsing the canonical text yields the same specs.
    expect(parseSizeInput(specsToText(parseSizeInput('W32-50, M50, C98').specs)).specs).toEqual(
      parseSizeInput('W32-50, M50, C98').specs,
    );
  });
});

describe('formatSizes', () => {
  it('returns an empty string for no specs', () => {
    expect(formatSizes([])).toBe('');
  });

  it('collapses a contiguous numeric run to "<min>–<max>"', () => {
    expect(formatSizes([r('56', '104', 6)])).toBe('56–104');
  });

  it('collapses a run with the women step of 2', () => {
    expect(formatSizes([r('36', '40')])).toBe('36–40');
  });

  it('does not treat a non-matching step as a run', () => {
    // Step 1 is not a known group step → truncated join.
    expect(formatSizes([r('1', '4', 1)])).toBe('1, 2, 3 +1');
  });

  it('joins the first three values and appends the remainder', () => {
    expect(formatSizes([r('XS', 'XL')])).toBe('XS, S, M +2');
  });

  it('joins up to three values without a remainder', () => {
    expect(formatSizes([l('XS'), l('S'), l('M')])).toBe('XS, S, M');
  });
});
