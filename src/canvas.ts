/**
 * Tells the colour behind the page, and each one after it: the app's theme may differ from the
 * system's, and MainActivity.kt paints the space around the page and the system's icons to match.
 */
export function followCanvas(tell: (red: number, green: number, blue: number) => void): void {
  const pixel = document.createElement('canvas').getContext('2d')!;
  // Painted, then read back: CSS has many ways to write a colour, and it may be see-through.
  const read = () => {
    const behind = [document.documentElement, document.body].map(
      (element) => getComputedStyle(element).backgroundColor,
    );
    // A webview is white behind a page without a colour.
    for (const color of ['white', ...behind]) {
      pixel.fillStyle = color;
      pixel.fillRect(0, 0, 1, 1);
    }
    const [red = 0, green = 0, blue = 0] = pixel.getImageData(0, 0, 1, 1).data;
    tell(red, green, blue);
  };
  // Where app/ui puts the theme chosen in its settings (lib/design/theme.svelte.ts).
  new MutationObserver(read).observe(document.documentElement, { attributeFilter: ['data-theme'] });
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', read);
  addEventListener('load', read);
}
