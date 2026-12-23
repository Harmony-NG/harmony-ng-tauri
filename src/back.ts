/** Whether an overlay is open: a closed one may stay in the page, hidden. */
const isOpen = (overlay: Element) =>
  overlay.checkVisibility({ checkVisibilityCSS: true }) && !overlay.closest('[aria-hidden="true"]');

/** Sends Escape to an overlay, and says whether it took it: app/ui's stop the event there. */
function takesEscape(overlay: Element): boolean {
  let taken = true;
  const ignored = () => (taken = false);
  addEventListener('keydown', ignored);
  overlay.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  );
  removeEventListener('keydown', ignored);
  return taken;
}

/**
 * Android's Back button, asked by MainActivity.kt: closes the sheet, dialog or menu on top, with
 * the Escape key they all listen for (app/ui, lib/components), and says whether there was one. One
 * that ignores the key does not hold Back.
 */
export function closeOverlay(): boolean {
  return [...document.querySelectorAll('[role="dialog"], [role="alertdialog"], [role="menu"]')]
    .filter(isOpen)
    .reverse()
    .some(takesEscape);
}
