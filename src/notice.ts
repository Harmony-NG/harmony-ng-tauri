/** How long a notice stays, as the web app's own (app/ui, lib/components/snackbar.svelte.ts). */
const DURATION_MS = 8000;

/**
 * Says `message` at the bottom of the page, in the looks of the web app's snackbar, which only the
 * web app can fill. It takes the place of the notice before it.
 */
export function showNotice(message: string): void {
  document.getElementById('harmony-ng-notice')?.remove();
  const notice = document.createElement('div');
  notice.id = 'harmony-ng-notice';
  notice.role = 'status';
  notice.style.cssText = `
    opacity: 0; position: fixed; z-index: 61; left: 50%; bottom: 96px; transform: translateX(-50%);
    box-sizing: border-box; width: max-content; max-width: min(560px, 100vw - 32px);
    padding: var(--space-3) var(--space-4); border-radius: var(--radius-key);
    background: var(--inverse); color: var(--on-inverse); box-shadow: var(--shadow-overlay);
    font-family: var(--font-sans); font-size: var(--size-body);`;
  document.body.append(notice);
  // Filled once it is there: a screen reader tells what changes in it.
  setTimeout(() => {
    notice.textContent = message;
    notice.style.opacity = '1';
  }, 100);
  notice.addEventListener('click', () => notice.remove());
  setTimeout(() => notice.remove(), DURATION_MS);
}
