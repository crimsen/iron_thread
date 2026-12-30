export type MeasurementId =
  | 'height'
  | 'neck'
  | 'shoulderWidth'
  | 'bust'
  | 'underbust'
  | 'waist'
  | 'hip'
  | 'backLength'
  | 'frontLength'
  | 'bustSpan'
  | 'armLength'
  | 'upperArm'
  | 'wrist'
  | 'thigh'
  | 'knee'
  | 'calf'
  | 'ankle'
  | 'inseam'
  | 'outseam'
  | 'rise';

export type Measurement = {
  key: MeasurementId;
  group: 'circumference' | 'length' | 'width';
  advanced: boolean;
  view: 'front' | 'back';
  label: string;
  help: string;
  min: number;
  max: number;
  /** Figure coordinates in the cropped single-figure SVG viewBox. */
  anchor: [number, number];
  /** Vertical position of the callout bubble beside the figure (SVG y). */
  labelY: number;
};

type MeasurementDefinition = [
  key: MeasurementId,
  group: Measurement['group'],
  advanced: boolean,
  view: Measurement['view'],
  minCm: number,
  maxCm: number,
  anchorX: number,
  anchorY: number,
  labelY: number,
];

const definitions: MeasurementDefinition[] = [
  ['height', 'length', false, 'front', 50, 250, 245, 90, 95],
  ['neck', 'circumference', false, 'front', 20, 60, 300, 148, 115],
  ['shoulderWidth', 'width', false, 'back', 20, 80, 210, 205, 205],
  ['bust', 'circumference', false, 'front', 50, 180, 245, 230, 215],
  ['underbust', 'circumference', true, 'front', 40, 160, 284, 270, 270],
  ['waist', 'circumference', false, 'front', 40, 180, 320, 310, 305],
  ['hip', 'circumference', false, 'front', 50, 200, 245, 355, 335],
  ['backLength', 'length', false, 'back', 20, 100, 320, 350, 380],
  ['frontLength', 'length', true, 'front', 20, 100, 284, 250, 250],
  ['bustSpan', 'width', true, 'front', 10, 50, 284, 240, 240],
  ['armLength', 'length', false, 'back', 20, 120, 193, 285, 285],
  ['upperArm', 'circumference', false, 'front', 10, 80, 362, 238, 205],
  ['wrist', 'circumference', false, 'front', 8, 40, 170, 418, 450],
  ['thigh', 'circumference', false, 'front', 20, 120, 320, 465, 415],
  ['knee', 'circumference', false, 'front', 15, 80, 245, 520, 550],
  ['calf', 'circumference', false, 'front', 15, 80, 320, 600, 645],
  ['ankle', 'circumference', false, 'front', 10, 50, 245, 665, 665],
  ['inseam', 'length', false, 'front', 30, 130, 307, 530, 525],
  ['outseam', 'length', true, 'front', 30, 160, 350, 470, 470],
  ['rise', 'length', true, 'front', 10, 60, 284, 350, 350],
];

export const measurements: Measurement[] = definitions.map(
  ([key, group, advanced, view, minCm, maxCm, anchorX, anchorY, labelY]) => ({
    key,
    group,
    advanced,
    view,
    label: `measurements.labels.${key}`,
    help: `measurements.help.${key}`,
    min: minCm / 100,
    max: maxCm / 100,
    anchor: [anchorX, anchorY],
    labelY,
  }),
);

export const coreMeasurementIds = measurements
  .filter((item) => !item.advanced)
  .map((item) => item.key);

export function parseCentimeters(input: string): number | undefined | null {
  const value = input.trim();
  if (!value) return undefined;
  if (!/^\d+(?:[.,]\d+)?$/.test(value)) return null;

  const meters = Number(value.replace(',', '.')) / 100;
  return Number.isFinite(meters) ? meters : null;
}

export function formatCentimeters(meters: number | null | undefined, locale = 'de'): string {
  if (meters == null) return '—';
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(meters * 100)} cm`;
}

export function isMeasurementValid(id: MeasurementId, value: number): boolean {
  const measurement = measurements.find((item) => item.key === id);
  return (
    measurement !== undefined &&
    Number.isFinite(value) &&
    value >= measurement.min &&
    value <= measurement.max
  );
}
