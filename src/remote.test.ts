import { afterEach, expect, test, vi } from 'vitest';
import { feelKeys, followRemote, pressVolumeKey } from './remote.ts';

afterEach(() => document.body.replaceChildren());

const KEYPAD = '<div class="keypad"><button class="remote-key"><i></i></button></div>';
const RUNNING = `<div class="running">${KEYPAD}</div>`;

test("tells when the running activity's remote comes and goes, once each", async () => {
  const tell = vi.fn();
  followRemote(tell);
  expect(tell.mock.calls).toEqual([[false]]);

  document.body.innerHTML = RUNNING;
  await vi.waitFor(() => expect(tell.mock.calls).toEqual([[false], [true]]));
  document.body.append('more');
  // A device's own remote has the same keypad.
  document.body.innerHTML = KEYPAD;
  await vi.waitFor(() => expect(tell.mock.calls).toEqual([[false], [true], [false]]));
});

test('a remote kept in the page but hidden is not on screen', async () => {
  document.body.innerHTML = `<main>${RUNNING}</main>`;
  const tell = vi.fn();
  followRemote(tell);
  const tab = document.querySelector('main')!;
  tab.hidden = true;
  await vi.waitFor(() => expect(tell.mock.calls).toEqual([[true], [false]]));
  tab.hidden = false;
  await vi.waitFor(() => expect(tell.mock.calls).toEqual([[true], [false], [true]]));
});

test('a volume key reaches the keypad, and nothing without one', () => {
  const heard: string[] = [];
  const hear = (event: Event) => heard.push(`${event.type} ${(event as KeyboardEvent).key}`);
  document.body.addEventListener('keydown', hear);
  document.body.addEventListener('keyup', hear);

  pressVolumeKey('keydown', 'AudioVolumeUp');
  expect(heard).toEqual([]);

  document.body.innerHTML = RUNNING;
  pressVolumeKey('keydown', 'AudioVolumeUp');
  pressVolumeKey('keyup', 'AudioVolumeUp');
  expect(heard).toEqual(['keydown AudioVolumeUp', 'keyup AudioVolumeUp']);
});

test('ticks for a key that sends, not for an inactive one or another button', () => {
  const tick = vi.fn();
  feelKeys(tick);
  document.body.innerHTML = `${RUNNING}<button class="remote-key" disabled></button><button></button>`;
  const touch = (selector: string) =>
    document.querySelector(selector)!.dispatchEvent(new Event('pointerdown', { bubbles: true }));

  touch('.remote-key:disabled');
  touch('button:not(.remote-key)');
  expect(tick).not.toHaveBeenCalled();
  touch('.remote-key i');
  expect(tick).toHaveBeenCalledOnce();
});
