/**
 * Zentrale Helfer zur Low-Stock-Bewertung von Stoffen (Fabrics).
 *
 * Damit Dashboard (`DashboardPage.vue`) und Stoffkarte (`FabricCard.vue`)
 * **dieselbe** Bewertungslogik verwenden, sind Schwellwerte und
 * Berechnungsfunktionen hier zentral definiert und dokumentiert.
 */

/** Prozentsatz der Gesamtlänge, unter dem ein Stoff als "Low Stock" gilt. */
export const LOW_STOCK_PERCENTAGE = 0.1;

/** Absolute Restlänge in Metern, unter der ein Stoff als "Low Stock" gilt. */
export const LOW_STOCK_ABSOLUTE_METERS = 0.5;

/**
 * Ergebnis der Verbrauchs-Berechnung eines Stoffes.
 */
export interface FabricStockUsage {
  /** Gesamtlänge des Stoffes in Metern (ursprünglich eingekauft). */
  totalLength: number;
  /** Verbrauchte Länge in Metern (Summe der `fabricLength`-Werte aus `fabric_x_project`). */
  usedLength: number;
  /** Verbleibende Länge in Metern – wird nie negativ (Minimum 0). */
  remainingLength: number;
}

/**
 * Berechnet die Bestands-Kennzahlen eines Stoffes aus Gesamtlänge und
 * verbrauchter Länge.
 *
 * @param totalLength - Eingekaufte Gesamtlänge in Metern.
 * @param usedLength  - Über alle Projekte verbrauchte Länge in Metern.
 * @returns Objekt mit Gesamtlänge, verbrauchter und verbleibender Länge.
 */
export function computeFabricStockUsage(
  totalLength: number,
  usedLength: number,
): FabricStockUsage {
  return {
    totalLength,
    usedLength,
    remainingLength: Math.max(0, totalLength - usedLength),
  };
}

/**
 * Prüft, ob ein Stoff als "Low Stock" eingestuft werden muss.
 *
 * Kriterien (bewusst identisch zu `FabricCard.vue`):
 * - die verbleibende Länge ist kleiner als {@link LOW_STOCK_PERCENTAGE} der
 *   Gesamtlänge (z. B. unter 10 %), ODER
 * - die verbleibende Länge ist kleiner als {@link LOW_STOCK_ABSOLUTE_METERS}
 *   (0,5 m).
 *
 * Stoffe ohne Gesamtlänge (`totalLength <= 0`) gelten nie als "Low Stock",
 * da ohne Ausgangsbestand keine sinnvolle Bewertung möglich ist.
 *
 * @param totalLength     - Gesamtlänge des Stoffes in Metern.
 * @param remainingLength - Verbleibende Länge des Stoffes in Metern.
 * @returns `true`, wenn der Bestand knapp wird.
 */
export function isFabricLowStock(totalLength: number, remainingLength: number): boolean {
  if (totalLength <= 0) return false;
  return (
    remainingLength < totalLength * LOW_STOCK_PERCENTAGE ||
    remainingLength < LOW_STOCK_ABSOLUTE_METERS
  );
}