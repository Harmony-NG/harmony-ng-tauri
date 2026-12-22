import { afterEach, expect, test, vi } from 'vitest';
import { followCanvas } from './canvas.ts';

afterEach(() => vi.unstubAllGlobals());

test('tells the colour behind the page as it loads and each time the theme changes', async () => {
  const system = new EventTarget();
  vi.stubGlobal('matchMedia', () => system);
  const tell = vi.fn();
  followCanvas(tell);
  expect(tell).not.toHaveBeenCalled();

  document.body.style.backgroundColor = 'rgb(246, 248, 251)';
  dispatchEvent(new Event('load'));
  expect(tell).toHaveBeenLastCalledWith('rgb(246, 248, 251)');

  document.body.style.backgroundColor = 'rgb(10, 14, 23)';
  document.documentElement.dataset.theme = 'dark';
  await vi.waitFor(() => expect(tell).toHaveBeenLastCalledWith('rgb(10, 14, 23)'));

  document.body.style.backgroundColor = 'rgb(0, 0, 0)';
  system.dispatchEvent(new Event('change'));
  expect(tell).toHaveBeenLastCalledWith('rgb(0, 0, 0)');
});
