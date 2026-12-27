// Size parsing/expansion helpers for patterns.
// Sizes are stored per pattern as a JSON array of {@link SizeSpec}: either a
// numeric/letter range (possibly with an explicit step) or a single label.
// Both variants may carry an optional group (kids/women/men) that disambiguates
// overlapping numeric bands and drives the default step.

/** Optional size group prefixing a spec. */
export type SizeGroupId = 'kids' | 'women' | 'men';

/** A quick-pick group of sizes (used for default-step inference). */
export type SizeGroup = {
  /** Stable id of the group (kids/women/men, plus letters/oneSize). */
  id: string;
  /** Values offered in this group, in display order. */
  values: string[];
  /** Step of a contiguous numeric run, or `null` for non-numeric groups. */
  step: number | null;
};

/** A pattern size: an inclusive range or a single free-text label. */
export type SizeSpec =
  | { kind: 'range'; from: string; to: string; step: number | null; group: SizeGroupId | null }
  | { kind: 'label'; value: string; group: SizeGroupId | null };

/** Ordered letter sizes, shared by the picker groups and range expansion. */
const LETTERS = ['XS', 'S', 'M', 'L', 'XL', 'XXL'] as const;

/** Stable value that identifies the "One Size" label; displayed localized. */
export const ONE_SIZE = 'One Size';

/** Numeric band definitions: `group` step applies to ranges within the bounds. */
const BANDS: Array<{ group: SizeGroupId; from: number; to: number; step: number }> = [
  { group: 'kids', from: 50, to: 176, step: 6 },
  { group: 'women', from: 32, to: 56, step: 2 },
  { group: 'men', from: 46, to: 62, step: 2 },
];

/** Build the ascending numeric range for a garment size group. */
const range = (from: number, to: number, step: number): string[] =>
  Array.from({ length: Math.floor((to - from) / step) + 1 }, (_, i) => String(from + i * step));

/** Quick-pick size groups, in display order. */
export const sizeGroups: SizeGroup[] = [
  ...BANDS.map((b) => ({ id: b.group, values: range(b.from, b.to, b.step), step: b.step })),
  { id: 'letters', values: [...LETTERS], step: null },
  { id: 'oneSize', values: [ONE_SIZE], step: null },
];

/** Default step per group (an explicit `/N` still overrides). */
const GROUP_STEP: Record<SizeGroupId, number> = { kids: 6, women: 2, men: 2 };

/** Canonical single-letter prefix per group, used by {@link specsToText}. */
const GROUP_PREFIX: Record<SizeGroupId, string> = { kids: 'K', women: 'D', men: 'H' };

/** Upper bound on expanded values, to keep a huge range from freezing the UI. */
const MAX_EXPANDED = 500;

const INTEGER = /^\d+$/;

/** Safe non-negative integer, or `null`. */
const toInt = (value: string): number | null => {
  if (!INTEGER.test(value)) return null;
  const n = Number(value);
  return Number.isSafeInteger(n) ? n : null;
};

/** Whether a value is a concrete size: digits or a known letter size. */
const isKnownSize = (value: string): boolean =>
  toInt(value) != null || LETTERS.includes(value.toUpperCase() as (typeof LETTERS)[number]);

/** Whether a remainder is a single size or a range whose endpoints are sizes. */
const isSizeExpression = (value: string): boolean => {
  // Ignore an optional trailing `/N` step, so `M110-162/2` still counts as a
  // grouped range (the step is applied after the prefix is split off).
  const core = value.replace(/\/\s*\d+\s*$/, '').trim();
  if (isKnownSize(core)) return true;
  const range = /^(.+?)\s*(?:-|bis|to)\s*(.+)$/i.exec(core);
  return range != null && isKnownSize(range[1]!.trim()) && isKnownSize(range[2]!.trim());
};

/**
 * Resolved step: an explicit step wins; a group uses its fixed step; otherwise
 * a band default based on the shared {@link BANDS}. `null` when none apply.
 */
export function defaultStep(
  from: string,
  to: string,
  group: SizeGroupId | null = null,
): number | null {
  if (group) return GROUP_STEP[group];
  const a = toInt(from);
  const b = toInt(to);
  if (a == null || b == null) return null;
  const band = BANDS.find((x) => a >= x.from && b <= x.to);
  return band ? band.step : null;
}

/** The resolved step for a range spec (`null` when it cannot be inferred). */
const resolvedStep = (spec: Extract<SizeSpec, { kind: 'range' }>): number | null =>
  spec.step ?? defaultStep(spec.from, spec.to, spec.group);

/**
 * Number of values a numeric range would expand to with its resolved step
 * (`0` when the range is not numeric or has no step). Used to reject ranges
 * that would exceed {@link MAX_EXPANDED}.
 */
const expansionCount = (spec: Extract<SizeSpec, { kind: 'range' }>): number => {
  const a = toInt(spec.from);
  const b = toInt(spec.to);
  if (a == null || b == null) return 0;
  const step = resolvedStep(spec);
  return step != null && step > 0 ? Math.floor((b - a) / step) + 1 : 0;
};

// ── Size tokens (stable identity for group + value) ─────────────

/**
 * Stable identity string for a sized value. A group is prefixed as
 * `"<group>:<value>"` so `K50`/`D50`/`H50` stay distinct; ungrouped values are
 * the plain value. Used for chip toggles, project size options and display keys.
 */
export function sizeToken(input: { group: SizeGroupId | null; value: string }): string {
  return input.group ? `${input.group}:${input.value}` : input.value;
}

/** Inverse of {@link sizeToken}. */
export function parseSizeToken(token: string): { group: SizeGroupId | null; value: string } {
  const idx = token.indexOf(':');
  if (idx === -1) return { group: null, value: token };
  const group = token.slice(0, idx);
  return {
    group: group === 'kids' || group === 'women' || group === 'men' ? group : null,
    value: token.slice(idx + 1),
  };
}

// ── Parsing ─────────────────────────────────────────────

/** Single-letter group prefixes; all except `M` are unambiguous. */
const LETTER_GROUPS: Record<string, SizeGroupId> = {
  K: 'kids',
  C: 'kids',
  D: 'women',
  W: 'women',
  H: 'men',
  M: 'men',
};

/** Word prefixes (may have a space before the size), case-insensitive. */
const WORD_GROUPS: Record<string, SizeGroupId> = {
  kinder: 'kids',
  kids: 'kids',
  children: 'kids',
  damen: 'women',
  women: 'women',
  herren: 'men',
  men: 'men',
  male: 'men',
};

/**
 * Split an optional group prefix off a token.
 *
 * Word prefixes (`Kinder`/`Kids`/`Children`, `Damen`/`Women`,
 * `Herren`/`Men`/`Male`) allow a space before the size. A single letter
 * (`K`,`C`,`D`,`W`,`H`,`M`) applies ONLY when immediately followed (no space) by
 * a valid size, so `M50`/`C98` become grouped sizes while a bare `M` or `Custom`
 * stays a plain label.
 */
const splitGroupPrefix = (raw: string): { group: SizeGroupId | null; rest: string } => {
  const word = /^([A-Za-z]+)\s+(.+)$/.exec(raw);
  if (word) {
    const group = WORD_GROUPS[word[1]!.toLowerCase()];
    if (group) return { group, rest: word[2]!.trim() };
  }

  const letter = /^([A-Za-z])(\S.*)$/.exec(raw);
  if (letter) {
    const group = LETTER_GROUPS[letter[1]!.toUpperCase()];
    const rest = letter[2]!.trim();
    if (group && isSizeExpression(rest)) return { group, rest };
  }

  return { group: null, rest: raw };
};

/**
 * Split a leading bare single letter separated by a space into its own token, so
 * `M 50` parses as the label `M` plus the label `50`. Word prefixes (`Kinder`,
 * `Damen`, …) and single letters directly attached to a size (`M50`) are left
 * intact.
 */
const splitLeadingLetter = (part: string): string[] => {
  const match = /^([A-Za-z])\s+(?=\S)/.exec(part);
  return match ? [match[1]!, part.slice(match[0].length)] : [part];
};

/**
 * Parse free-text size input into specs. Tolerant: valid tokens still parse
 * when others are rejected; rejected tokens are reported in `errors` with their
 * original text.
 *
 * Grammar (per token; separators `,`/`;` or a standalone `und`/`and`):
 *   - optional group prefix (see {@link splitGroupPrefix})
 *   - optional leading `von`/`from`
 *   - `from <rangeSep> to` with rangeSep `-`, `–`, `bis` or `to`
 *   - optional trailing step `/<N>` (positive; not allowed on letter ranges)
 *   - a single value becomes a `label` spec.
 */
export function parseSizeInput(text: string): { specs: SizeSpec[]; errors: string[] } {
  const specs: SizeSpec[] = [];
  const errors: string[] = [];
  const normalized = text.replace(/–/g, '-').replace(/\s+/g, ' ').trim();
  if (!normalized) return { specs, errors };

  // Split on `,`/`;`, then split off standalone `und`/`and` connector words,
  // then a leading bare single letter separated by a space (`M 50` → `M` + `50`).
  const tokens = normalized
    .split(/[,;]/)
    .flatMap((part) => part.split(/\s+und\s+|\s+and\s+/i))
    .flatMap(splitLeadingLetter)
    .map((token) => token.trim())
    .filter((token) => token.length > 0);

  for (const raw of tokens) {
    const { group, rest: afterGroup } = splitGroupPrefix(raw);
    let token = afterGroup.replace(/^(von|from)\s+/i, '').trim();

    // Optional `/<N>` step suffix. A non-positive step is rejected.
    let step: number | null = null;
    const stepMatch = /^(.*?)\s*\/\s*(\d+)$/.exec(token);
    if (stepMatch) {
      const parsed = Number(stepMatch[2]);
      if (!Number.isSafeInteger(parsed) || parsed <= 0) {
        errors.push(raw);
        continue;
      }
      token = stepMatch[1]!.trim();
      step = parsed;
    }

    // Range: `from <sep> to` with `-`, `bis` or `to` as separator.
    const rangeMatch = /^(.+?)\s*(?:-|\bbis\b|\bto\b)\s*(.+)$/i.exec(token);
    if (rangeMatch) {
      const from = rangeMatch[1]!.trim();
      const to = rangeMatch[2]!.trim();
      if (!from || !to) {
        errors.push(raw);
        continue;
      }
      const numeric = toInt(from) != null && toInt(to) != null;
      // A step only applies to numeric, forward ranges.
      if (step != null && !numeric) {
        errors.push(raw);
        continue;
      }
      // Out-of-range magnitudes (all digits but not safe integers) are rejected.
      if ((INTEGER.test(from) && toInt(from) == null) || (INTEGER.test(to) && toInt(to) == null)) {
        errors.push(raw);
        continue;
      }
      if (numeric && toInt(from)! > toInt(to)!) {
        errors.push(raw);
        continue;
      }
      // Reject a range that cannot be materialised within the cap.
      const candidate = { kind: 'range', from, to, step, group } as const;
      if (numeric && expansionCount(candidate) > MAX_EXPANDED) {
        errors.push(raw);
        continue;
      }
      specs.push({ ...candidate });
      continue;
    }

    // A bare `/<N>` with no range or a stray separator is malformed.
    if (step != null) {
      errors.push(raw);
      continue;
    }
    if (!token || /[-/]/.test(token)) {
      errors.push(raw);
      continue;
    }
    specs.push({ kind: 'label', value: token, group });
  }

  return { specs, errors };
}

// ── Expansion ─────────────────────────────────────────────

/** Expand a single spec to its concrete values, or `null` when it would exceed the cap. */
const expandSpec = (spec: SizeSpec): string[] | null => {
  if (spec.kind === 'label') return [spec.value];

  const a = toInt(spec.from);
  const b = toInt(spec.to);
  if (a != null && b != null) {
    const step = resolvedStep(spec);
    if (step != null && step > 0) {
      const count = Math.floor((b - a) / step) + 1;
      if (count > MAX_EXPANDED) return null;
      const out: string[] = [];
      for (let v = a; v <= b; v += step) out.push(String(v));
      return out;
    }
    return [String(a), String(b)];
  }

  const fromIdx = LETTERS.indexOf(spec.from.toUpperCase() as (typeof LETTERS)[number]);
  const toIdx = LETTERS.indexOf(spec.to.toUpperCase() as (typeof LETTERS)[number]);
  if (fromIdx > -1 && toIdx > -1 && fromIdx <= toIdx) {
    return LETTERS.slice(fromIdx, toIdx + 1) as unknown as string[];
  }
  return [spec.from, spec.to];
};

/**
 * Expand specs to concrete size values. Numeric ranges use their resolved step
 * (explicit, group, or {@link defaultStep}); letter ranges expand over the known
 * letters; an unresolvable range falls back to its two endpoints; labels pass
 * through. De-duplicated, preserving order. A spec whose expansion would exceed
 * {@link MAX_EXPANDED} values is skipped.
 */
export function expandSizes(specs: SizeSpec[]): string[] {
  return [...new Set(specs.flatMap((spec) => expandSpec(spec) ?? []))];
}

/**
 * Whether a spec can be expanded within {@link MAX_EXPANDED} (used to guard
 * saving ranges that are too large to materialize).
 */
export function isExpandable(spec: SizeSpec): boolean {
  return expandSpec(spec) != null;
}

/**
 * Expansion info for a numeric range: the resolved step, the last value the
 * step actually reaches, and whether that value equals `to`. `null` when the
 * range is not numeric, has no resolved step, or would exceed {@link MAX_EXPANDED}.
 */
export function describeRange(
  spec: Extract<SizeSpec, { kind: 'range' }>,
): { step: number; lastValue: number; coversEnd: boolean } | null {
  const a = toInt(spec.from);
  const b = toInt(spec.to);
  if (a == null || b == null) return null;
  const step = resolvedStep(spec);
  if (step == null || step <= 0) return null;
  if (Math.floor((b - a) / step) + 1 > MAX_EXPANDED) return null;
  const lastValue = a + Math.floor((b - a) / step) * step;
  return { step, lastValue, coversEnd: lastValue === b };
}

/**
 * Expanded sizes grouped for display: one entry per spec with its group label
 * (`null` when the spec has no group). Order preserved. Specs that cannot be
 * expanded are omitted.
 */
export function groupedSizes(
  specs: SizeSpec[],
): Array<{ group: SizeGroupId | null; values: string[] }> {
  return specs.flatMap((spec) => {
    const values = expandSpec(spec);
    return values == null ? [] : [{ group: spec.group, values }];
  });
}

/** Canonical editable text for specs (group prefix + range keep stored values). */
export function specsToText(specs: SizeSpec[]): string {
  return specs
    .map((spec) => {
      const prefix = spec.group ? GROUP_PREFIX[spec.group] : '';
      const body =
        spec.kind === 'label'
          ? spec.value
          : spec.step != null
            ? `${spec.from}-${spec.to}/${spec.step}`
            : `${spec.from}-${spec.to}`;
      return `${prefix}${body}`;
    })
    .join(', ');
}

/**
 * Compact summary for the pattern card. Collapses a contiguous numeric run to
 * `"<min>–<max>"` (when the step matches a group); otherwise the first three
 * values plus a `+n` remainder.
 */
export function formatSizes(specs: SizeSpec[]): string {
  const sizes = expandSizes(specs);
  if (sizes.length === 0) return '';
  const nums = sizes.map(Number);
  if (nums.every((n) => Number.isInteger(n))) {
    const sorted = [...nums].sort((a, b) => a - b);
    const step = sorted.length < 2 ? null : sorted[1]! - sorted[0]!;
    const contiguous =
      step != null && sorted.every((n, i) => i === 0 || n - sorted[i - 1]! === step);
    if (contiguous && sizeGroups.some((g) => g.step === step)) {
      return `${sorted[0]}–${sorted[sorted.length - 1]}`;
    }
  }
  const head = sizes.slice(0, 3).join(', ');
  return sizes.length > 3 ? `${head} +${sizes.length - 3}` : head;
}
