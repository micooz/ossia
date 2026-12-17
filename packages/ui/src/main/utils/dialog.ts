import { registerDialogFallback } from '../../polyfills.ts';

import 'dialog-polyfill/dist/dialog-polyfill.css';

export { cancelDialog, closeDialog } from '../../lib/dialog.ts';

const fallbackFocus = new WeakMap<HTMLDialogElement, HTMLElement>();

/** Open a modal on both native and older WebViews. */
export function openDialog(
  dialog: HTMLDialogElement,
  invoker?: HTMLElement,
  { dragRegion = true }: { dragRegion?: boolean } = {},
) {
  // Native backdrop events target the dialog, allowing the window to be dragged.
  if (dragRegion) dialog.setAttribute('data-tauri-drag-region', '');
  if (registerDialogFallback(dialog)) {
    dialog.setAttribute('aria-modal', 'true');
    dialog.addEventListener('close', () => {
      const previousFocus = fallbackFocus.get(dialog);
      fallbackFocus.delete(dialog);
      if (previousFocus) {
        window.setTimeout(() => {
          if (!document.activeElement?.closest('dialog[open]')) previousFocus.focus();
        }, 0);
      }
    });
  }
  const focused = invoker ?? document.activeElement;
  if (dialog.getAttribute('aria-modal') === 'true' && focused instanceof HTMLElement) {
    fallbackFocus.set(dialog, focused);
  }
  dialog.showModal();
}
