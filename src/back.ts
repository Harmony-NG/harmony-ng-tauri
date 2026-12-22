/**
 * Android's Back button, asked by MainActivity.kt: closes the sheet, dialog or menu on top, with
 * the Escape key they all listen for (app/ui, lib/components), and says whether there was one.
 */
export function closeOverlay(): boolean {
  const overlay = [
    ...document.querySelectorAll('[role="dialog"], [role="alertdialog"], [role="menu"]'),
  ].at(-1);
  overlay?.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
  );
  return overlay !== undefined;
}
