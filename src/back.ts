/** Whether an overlay is open: a closed one may stay in the page, hidden. */
const isOpen = (overlay: Element) =>
  overlay.checkVisibility({ checkVisibilityCSS: true }) && !overlay.closest('[aria-hidden="true"]');

/**
 * Android's Back button, asked by MainActivity.kt: closes the sheet, dialog or menu on top, with
 * the Escape key they all listen for (app/ui, lib/components), and says whether there was one.
 */
export function closeOverlay(): boolean {
  const overlay = [
    ...document.querySelectorAll('[role="dialog"], [role="alertdialog"], [role="menu"]'),
  ]
    .filter(isOpen)
    .at(-1);
  overlay?.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  );
  return overlay !== undefined;
}
