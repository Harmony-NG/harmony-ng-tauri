import { afterEach, expect, test } from 'vitest';
import { closeOverlay } from './back.ts';

// jsdom has no layout: what a browser says of the styles below.
Element.prototype.checkVisibility = function (options) {
  if (options?.checkVisibilityCSS && getComputedStyle(this).visibility !== 'visible') return false;
  if (getComputedStyle(this).display === 'none') return false;
  return this.parentElement?.checkVisibility() ?? true;
};

afterEach(() => document.body.replaceChildren());

/** An overlay as app/ui's: Escape closes it, and goes no further. */
function open(role: string, parent: Element = document.body): HTMLElement {
  const overlay = document.createElement('div');
  overlay.setAttribute('role', role);
  overlay.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return;
    event.stopPropagation();
    overlay.remove();
  });
  parent.append(overlay);
  return overlay;
}

test('Back closes the overlay on top, one at a time', () => {
  const sheet = open('dialog');
  const menu = open('menu', sheet);
  const alert = open('alertdialog');

  expect(closeOverlay()).toBe(true);
  expect([sheet, menu, alert].map((overlay) => overlay.isConnected)).toEqual([true, true, false]);
  expect(closeOverlay()).toBe(true);
  expect([sheet, menu].map((overlay) => overlay.isConnected)).toEqual([true, false]);
  expect(closeOverlay()).toBe(true);
  expect(sheet.isConnected).toBe(false);
});

test('Back is left to the system without an overlay', () => {
  expect(closeOverlay()).toBe(false);
});

test.each([
  ['display: none', (overlay: HTMLElement) => (overlay.style.display = 'none')],
  ['visibility: hidden', (overlay: HTMLElement) => (overlay.style.visibility = 'hidden')],
  ['the hidden attribute', (overlay: HTMLElement) => (overlay.hidden = true)],
  ['aria-hidden', (overlay: HTMLElement) => overlay.setAttribute('aria-hidden', 'true')],
  ['a hidden parent', (overlay: HTMLElement) => (overlay.parentElement!.hidden = true)],
])('Back passes over an overlay kept in the page with %s', (_, hide) => {
  const sheet = open('dialog');
  const menu = open('menu', document.body.appendChild(document.createElement('div')));
  hide(menu);

  expect(closeOverlay()).toBe(true);
  expect([sheet, menu].map((overlay) => overlay.isConnected)).toEqual([false, true]);
  expect(closeOverlay()).toBe(false);
});

test('Back passes over an overlay that ignores Escape', () => {
  const sheet = open('dialog');
  const list = document.body.appendChild(document.createElement('div'));
  list.setAttribute('role', 'menu');

  expect(closeOverlay()).toBe(true);
  expect([sheet, list].map((overlay) => overlay.isConnected)).toEqual([false, true]);
  expect(closeOverlay()).toBe(false);
});

test('Back is taken by an overlay that closes after a moment', () => {
  const sheet = document.body.appendChild(document.createElement('div'));
  sheet.setAttribute('role', 'dialog');
  sheet.addEventListener('keydown', (event) => event.stopPropagation());

  expect(closeOverlay()).toBe(true);
});
