import { afterEach, expect, test, vi } from 'vitest';
import { followCanvas } from './canvas.ts';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** jsdom does not paint: keeps the colours painted, and gives back the pixel it is told to. */
function fakePixel() {
  const pixel = { painted: [] as string[], data: [0, 0, 0, 255] };
  const context = {
    fillStyle: '',
    fillRect: () => pixel.painted.push(context.fillStyle),
    getImageData: () => ({ data: Uint8ClampedArray.from(pixel.data) }),
  };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(
    context as unknown as CanvasRenderingContext2D,
  );
  return pixel;
}

test('tells the colour behind the page as it loads and each time the theme changes', async () => {
  const system = new EventTarget();
  vi.stubGlobal('matchMedia', () => system);
  const pixel = fakePixel();
  const tell = vi.fn();
  followCanvas(tell);
  expect(tell).not.toHaveBeenCalled();

  pixel.data = [246, 248, 251, 255];
  dispatchEvent(new Event('load'));
  expect(tell).toHaveBeenLastCalledWith(246, 248, 251);

  pixel.data = [10, 14, 23, 255];
  document.documentElement.dataset.theme = 'dark';
  await vi.waitFor(() => expect(tell).toHaveBeenLastCalledWith(10, 14, 23));

  pixel.data = [0, 0, 0, 255];
  system.dispatchEvent(new Event('change'));
  expect(tell).toHaveBeenLastCalledWith(0, 0, 0);
});

test('paints the page over its root, over the white of a webview', () => {
  vi.stubGlobal('matchMedia', () => new EventTarget());
  const pixel = fakePixel();
  document.documentElement.style.backgroundColor = 'rgb(1, 2, 3)';
  document.body.style.backgroundColor = 'rgba(4, 5, 6, 0.5)';
  followCanvas(vi.fn());
  dispatchEvent(new Event('load'));
  expect(pixel.painted.slice(-3)).toEqual(['white', 'rgb(1, 2, 3)', 'rgba(4, 5, 6, 0.5)']);
});
