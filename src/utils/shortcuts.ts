/**
 * Global keyboard shortcuts shared by the fabric, pattern and project pages.
 *
 * The pages own their dialogs and master-detail selection; this module only
 * wires the window-level keydown handling so the three pages stay consistent.
 */
import { onMounted, onUnmounted } from 'vue';

/** True when the event target is a text-entry element that should keep its keys. */
const isEditableTarget = (target: EventTarget | null): boolean => {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target.tagName === 'INPUT' ||
    target.tagName === 'TEXTAREA' ||
    target.tagName === 'SELECT'
  );
};

export interface GlobalShortcutOptions {
  /** Opens the page's "add" dialog (Ctrl/Cmd+N). */
  onNew: () => void;
  /** Clears the master-detail selection (Escape, only when no dialog is open). */
  onEscape: () => void;
  /** Whether one of the page's dialogs is currently open. */
  isDialogOpen: () => boolean;
}

/**
 * Registers window-level shortcuts for the lifetime of the calling component.
 *
 * - Ctrl/Cmd+N opens the add dialog, unless a dialog or a text field is active.
 * - Escape clears the selection; while a dialog is open it stays with the dialog.
 */
export const useGlobalShortcuts = ({
  onNew,
  onEscape,
  isDialogOpen,
}: GlobalShortcutOptions): void => {
  const onKeydown = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      if (!isDialogOpen()) onEscape();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'n') {
      if (isDialogOpen() || isEditableTarget(event.target)) return;
      event.preventDefault();
      onNew();
    }
  };

  onMounted(() => window.addEventListener('keydown', onKeydown));
  onUnmounted(() => window.removeEventListener('keydown', onKeydown));
};

/**
 * Moves focus to the previous/next card in DOM order (ArrowUp/ArrowDown).
 * Only elements explicitly marked with `data-focusable-card` are eligible, so
 * inner inputs/actions of a card are skipped. No-op unless the currently
 * focused element is itself one of those cards.
 */
export const moveCardFocus = (event: KeyboardEvent, container: HTMLElement | null): void => {
  if (!container || (event.key !== 'ArrowUp' && event.key !== 'ArrowDown')) return;
  const cards = Array.from(container.querySelectorAll<HTMLElement>('[data-focusable-card]'));
  const index = cards.indexOf(document.activeElement as HTMLElement);
  if (index === -1) return;
  const target = cards[event.key === 'ArrowDown' ? index + 1 : index - 1];
  if (!target) return;
  event.preventDefault();
  target.focus();
};
