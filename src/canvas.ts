/**
 * Tells the colour behind the page, and each one after it: the app's theme may differ from the
 * system's, and MainActivity.kt paints the space around the page and the system's icons to match.
 */
export function followCanvas(tell: (color: string) => void): void {
  const read = () => tell(getComputedStyle(document.body).backgroundColor);
  // Where app/ui puts the theme chosen in its settings (lib/design/theme.svelte.ts).
  new MutationObserver(read).observe(document.documentElement, { attributeFilter: ['data-theme'] });
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', read);
  addEventListener('load', read);
}
