import { describe, expect, it } from 'vitest';
import {
  formatCentimeters,
  isMeasurementValid,
  measurements,
  parseCentimeters,
} from '../measurements';
import de from 'src/i18n/de';
import en from 'src/i18n/en-US';
describe('body measurements', () => {
  it('parses blank, decimal comma and dot in canonical metres', () => {
    expect(parseCentimeters('')).toBeUndefined();
    expect(parseCentimeters('92,5')).toBe(0.925);
    expect(parseCentimeters('92.5')).toBe(0.925);
    expect(parseCentimeters('9x')).toBeNull();
  });
  it('formats centimetres in the requested locale', () => {
    expect(formatCentimeters(0.925, 'de')).toBe('92,5 cm');
    expect(formatCentimeters(0.92, 'en-US')).toBe('92 cm');
  });
  it('has a translated label and an anchor for every core measurement', () => {
    expect(measurements).toHaveLength(20);
    for (const item of measurements) {
      const key = item.key as keyof typeof de.measurements.labels;
      expect(key in de.measurements.labels).toBe(true);
      expect(key in en.measurements.labels).toBe(true);
      expect(key in de.measurements.shortLabels).toBe(true);
      expect(key in en.measurements.shortLabels).toBe(true);
      if (!item.advanced) expect(item.anchor).toHaveLength(2);
    }
  });
  it('validates against each measurement bounds', () => {
    expect(isMeasurementValid('height', 1.7)).toBe(true);
    expect(isMeasurementValid('height', 3)).toBe(false);
  });
});
