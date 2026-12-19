/**
 * Tests für die zentralen Low-Stock-Helfer (`src/utils/fabricStock.ts`).
 *
 * Sichert das Verhalten von `computeFabricStockUsage` (Verbrauch / Restbestand)
 * und `isFabricLowStock` inklusive der definierten Schwellwerte ab.
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect } from 'vitest';
import {
  LOW_STOCK_ABSOLUTE_METERS,
  LOW_STOCK_PERCENTAGE,
  computeFabricStockUsage,
  isFabricLowStock,
} from 'src/utils/fabricStock';

describe('fabricStock', () => {
  describe('computeFabricStockUsage', () => {
    it('berechnet den Restbestand als Gesamtlänge minus Verbrauch', () => {
      const result = computeFabricStockUsage(10, 3.5);

      expect(result.totalLength).toBe(10);
      expect(result.usedLength).toBeCloseTo(3.5);
      expect(result.remainingLength).toBeCloseTo(6.5);
    });

    it('kappt negative Restbestände auf 0', () => {
      // Mehr verbraucht als vorhanden → kein negativer Bestand
      const result = computeFabricStockUsage(5, 7);

      expect(result.remainingLength).toBe(0);
    });

    it('verarbeitet einen leeren Bestand (Gesamtlänge 0)', () => {
      const result = computeFabricStockUsage(0, 0);

      expect(result.totalLength).toBe(0);
      expect(result.usedLength).toBe(0);
      expect(result.remainingLength).toBe(0);
    });

    it('übernimmt Verbrauch auch ohne Verbrauchs-Einträge (used = 0)', () => {
      const result = computeFabricStockUsage(4, 0);

      expect(result.remainingLength).toBeCloseTo(4);
    });
  });

  describe('isFabricLowStock', () => {
    it('gilt als Low Stock, wenn der Rest unter 10 % der Gesamtlänge liegt', () => {
      // 20 m total, 1.5 m Rest = 7,5 % → unter 10 %
      expect(isFabricLowStock(20, 1.5)).toBe(true);
    });

    it('gilt als Low Stock, wenn der Rest unter 0,5 m liegt (auch über 10 %)', () => {
      // 3 m total, 0.4 m Rest = 13,3 % → aber unter 0,5 m absolut
      expect(isFabricLowStock(3, 0.4)).toBe(true);
    });

    it('gilt NICHT als Low Stock bei ausreichendem Restbestand', () => {
      expect(isFabricLowStock(20, 10)).toBe(false);
    });

    it('gilt NICHT als Low Stock, wenn die Gesamtlänge fehlt/ungültig ist', () => {
      expect(isFabricLowStock(0, 0)).toBe(false);
      expect(isFabricLowStock(-1, 0)).toBe(false);
    });

    it('verwendet die zentral definierten Schwellwerte', () => {
      expect(LOW_STOCK_PERCENTAGE).toBe(0.1);
      expect(LOW_STOCK_ABSOLUTE_METERS).toBe(0.5);
    });
  });
});
