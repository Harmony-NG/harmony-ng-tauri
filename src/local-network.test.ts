import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { localNetworkAllowed } from './local-network.ts';

const screen = () => document.querySelector('dialog');

beforeEach(() => {
  // jsdom has none.
  HTMLDialogElement.prototype.showModal = vi.fn();
});

afterEach(() => {
  document.body.replaceChildren();
  document.documentElement.lang = '';
});

test('lets the page go on where the network needs no permission, or has it', async () => {
  await localNetworkAllowed();
  await localNetworkAllowed({ isAllowed: () => true, ask: vi.fn() });
  document.dispatchEvent(new Event('DOMContentLoaded'));
  expect(screen()).toBeNull();
});

test('holds the page back and says why, in its language, until the network is allowed', async () => {
  const ask = vi.fn();
  const allowed = vi.fn();
  void localNetworkAllowed({ isAllowed: () => false, ask }).then(allowed);
  document.dispatchEvent(new Event('DOMContentLoaded'));
  expect(HTMLDialogElement.prototype.showModal).toHaveBeenCalledOnce();
  expect(screen()!.querySelector('p')!.textContent).toContain('“Nearby devices”');
  document.documentElement.lang = 'fr';
  await vi.waitFor(() =>
    expect(screen()!.querySelector('p')!.textContent).toContain('« Appareils à proximité »'),
  );

  expect(ask).not.toHaveBeenCalled();
  screen()!.querySelector('button')!.click();
  expect(ask).toHaveBeenCalledOnce();
  expect(screen()!.dispatchEvent(new Event('cancel', { cancelable: true }))).toBe(false);
  expect(allowed).not.toHaveBeenCalled();
});
