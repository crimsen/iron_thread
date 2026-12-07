/**
 * Tests für die Dialog-Scroll-CSS-Regeln in app.scss.
 *
 * Prüft, dass die kritischen Overflow-Überschreibungen in der CSS-Datei
 * vorhanden sind – diese sind notwendig, damit Dialoge vertikal scrollen
 * statt horizontal.
 *
 * @vitest-environment node
 */

import { describe, it, expect } from 'vitest';
import { readFileSync } from 'fs';
import { resolve } from 'path';

/** Liest den Inhalt der app.scss als String. */
const cssContent = readFileSync(resolve(__dirname, '../app.scss'), 'utf-8');

describe('app.scss Dialog-Scroll-Regeln', () => {
  /**
   * Prüft, ob `.q-dialog .q-card.glass` die `overflow-y: auto`-Regel enthält
   * (Überschreibung der Basis-Regel `.q-card.glass` mit `overflow: hidden`).
   */
  it('enthält overflow-y: auto für .q-dialog .q-card.glass', () => {
    expect(cssContent).toMatch(/\.q-dialog\s*\{/);
    expect(cssContent).toMatch(/\s*\.q-card\.glass\s*\{/);
    expect(cssContent).toContain('overflow-y: auto');
  });

  /**
   * Prüft, ob `.q-dialog .q-card.glass` die `overflow-x: hidden`-Regel enthält
   * (verhindert horizontale Scrollleiste bei breiten Formularfeldern).
   */
  it('enthält overflow-x: hidden für .q-dialog .q-card.glass', () => {
    expect(cssContent).toContain('overflow-x: hidden');
  });

  /**
   * Prüft, ob `.q-dialog .q-card.glass` eine `max-height`-Begrenzung setzt
   * (standardmäßig `85vh`), damit der Dialog nicht den gesamten Bildschirm füllt.
   */
  it('enthält max-height für .q-dialog .q-card.glass', () => {
    expect(cssContent).toContain('max-height: 85vh');
  });

  /**
   * Prüft, ob `.q-dialog .q-card.glass .q-card__section` die
   * `overflow-y: auto`-Regel enthält, damit der Inhaltsbereich
   * unabhängig von Toolbar und Actions scrollen kann.
   */
  it('enthält overflow-y: auto für .q-card__section im Dialog', () => {
    const dialogSectionMatch = cssContent.match(
      /\.q-dialog\s*\{[\s\S]*?\.q-card__section\s*\{[\s\S]*?\}/,
    );
    expect(dialogSectionMatch).not.toBeNull();
    expect(dialogSectionMatch![0]).toContain('overflow-y: auto');
  });

  /**
   * Prüft, ob die Basis-Regel `.q-card.glass` (außerhalb von Dialogen)
   * weiterhin `overflow: hidden` setzt – diese sollte für Karten in
   * der Listenansicht erhalten bleiben.
   */
  it('behält overflow: hidden für .q-card.glass (Basis-Regel)', () => {
    expect(cssContent).toContain('.q-card.glass');
    expect(cssContent).toContain('overflow: hidden');
  });

  /**
   * Prüft, ob `.q-card__section` im Dialog als Flex-Scrollbereich dient
   * (min-height: 0 + flex) – so bleiben Toolbar und Actions fix und nur der
   * Inhalt scrollt (ersetzt die frühere max-height-Lösung).
   */
  it('nutzt einen Flex-Scrollbereich für .q-card__section im Dialog', () => {
    const dialogSectionMatch = cssContent.match(
      /\.q-dialog\s*\{[\s\S]*?\.q-card__section\s*\{[\s\S]*?\}/,
    );
    expect(dialogSectionMatch).not.toBeNull();
    expect(dialogSectionMatch![0]).toContain('min-height: 0');
    expect(dialogSectionMatch![0]).toContain('flex: 1 1 auto');
  });

  /**
   * Prüft, ob die Dialog-Card als Flex-Spalte layoutet wird.
   */
  it('macht die Dialog-Card zu einer Flex-Spalte', () => {
    expect(cssContent).toMatch(/flex-direction: column/);
  });
});
