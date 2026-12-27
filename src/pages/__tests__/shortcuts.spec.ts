/**
 * Tests für die globalen Tastatur-Shortcuts (Ctrl/Cmd+N, Escape) und die
 * Fokus-Navigation in den Listen (↑/↓).
 *
 * @vitest-environment happy-dom
 */
import { describe, it, expect, beforeEach, afterEach, vi, type Mock } from 'vitest';
import { mount, type VueWrapper } from '@vue/test-utils';
import { defineComponent, h } from 'vue';
import { moveCardFocus, useGlobalShortcuts } from 'src/utils/shortcuts';

describe('useGlobalShortcuts', () => {
  let onNew: Mock<() => void>;
  let onEscape: Mock<() => void>;
  let dialogOpen: boolean;
  let wrapper: VueWrapper;

  const keydown = (init: KeyboardEventInit, target: EventTarget = window) => {
    target.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, ...init }));
  };

  beforeEach(() => {
    onNew = vi.fn();
    onEscape = vi.fn();
    dialogOpen = false;
    wrapper = mount(
      defineComponent({
        setup() {
          useGlobalShortcuts({ onNew, onEscape, isDialogOpen: () => dialogOpen });
          return () => h('div');
        },
      }),
    );
  });

  afterEach(() => {
    wrapper.unmount();
    document.body.innerHTML = '';
  });

  it('ruft den Handler bei Ctrl+N auf', () => {
    keydown({ key: 'n', ctrlKey: true });
    expect(onNew).toHaveBeenCalledTimes(1);
  });

  it('ruft den Handler bei Cmd+N (metaKey) auf', () => {
    keydown({ key: 'n', metaKey: true });
    expect(onNew).toHaveBeenCalledTimes(1);
  });

  it('löst Ctrl+N nicht bei fokussiertem Eingabefeld aus', () => {
    const input = document.createElement('input');
    document.body.appendChild(input);
    keydown({ key: 'n', ctrlKey: true }, input);
    expect(onNew).not.toHaveBeenCalled();
  });

  it('löst Ctrl+N nicht aus, wenn ein Dialog offen ist', () => {
    dialogOpen = true;
    keydown({ key: 'n', ctrlKey: true });
    expect(onNew).not.toHaveBeenCalled();
  });

  it('hebt bei Escape die Auswahl auf (kein Dialog offen)', () => {
    keydown({ key: 'Escape' });
    expect(onEscape).toHaveBeenCalledTimes(1);
  });

  it('lässt Escape bei offenem Dialog dem Dialog', () => {
    dialogOpen = true;
    keydown({ key: 'Escape' });
    expect(onEscape).not.toHaveBeenCalled();
  });
});

describe('moveCardFocus', () => {
  const buildList = (count: number): HTMLElement => {
    document.body.innerHTML = `<div id="list">${Array.from(
      { length: count },
      (_, i) =>
        `<div data-focusable-card tabindex="0" role="button">Karte ${i}<button tabindex="0">Aktion ${i}</button></div>`,
    ).join('')}</div>`;
    return document.getElementById('list') as HTMLElement;
  };

  const cardsOf = (container: HTMLElement) =>
    Array.from(container.querySelectorAll<HTMLElement>('[data-focusable-card]'));

  it('verschiebt den Fokus mit ↓/↑ in DOM-Reihenfolge', () => {
    const container = buildList(3);
    const cards = cardsOf(container);
    cards[0]!.focus();

    moveCardFocus(new KeyboardEvent('keydown', { key: 'ArrowDown' }), container);
    expect(document.activeElement).toBe(cards[1]);

    moveCardFocus(new KeyboardEvent('keydown', { key: 'ArrowUp' }), container);
    expect(document.activeElement).toBe(cards[0]);
  });

  it('überspringt innere Bedienelemente und tut nichts am Rand', () => {
    const container = buildList(2);
    const cards = cardsOf(container);

    // Fokus auf einer inneren Aktion (nicht markiert) → keine Bewegung
    const innerAction = container.querySelector('button') as HTMLElement;
    innerAction.focus();
    moveCardFocus(new KeyboardEvent('keydown', { key: 'ArrowDown' }), container);
    expect(document.activeElement).toBe(innerAction);

    // Letzte Karte + ↓ bleibt stehen
    cards[1]!.focus();
    moveCardFocus(new KeyboardEvent('keydown', { key: 'ArrowDown' }), container);
    expect(document.activeElement).toBe(cards[1]);
  });
});
