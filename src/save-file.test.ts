import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi, type Mock } from 'vitest';
import { PART_BYTES, saveFiles } from './save-file.ts';

/** What the native side got, and what it answers to each command. */
let calls: string[];
let parts: string[];
let answers: Record<string, () => unknown>;
let browserClick: Mock<() => void>;

const notice = () => document.getElementById('harmony-ng-notice')?.textContent;

/** As app/ui does (features/settings/backup/save-file.ts), but lets go of the address at once. */
function saveFile(name: string, content: string): void {
  const url = URL.createObjectURL(new Blob([content]));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

beforeEach(() => {
  calls = [];
  parts = [];
  answers = { save_file_open: () => true };
  mockIPC((command, args) => {
    const { name, content } = args as { name?: string; content?: string };
    calls.push(name ? `${command} ${name}` : command);
    if (content !== undefined) parts.push(atob(content));
    return answers[command]?.();
  });
  // jsdom has neither.
  let last = 0;
  URL.createObjectURL = () => `blob:http://localhost/${++last}`;
  URL.revokeObjectURL = () => {};
  browserClick = vi.fn();
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(browserClick);
  saveFiles();
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  document.body.replaceChildren();
  document.documentElement.lang = '';
});

test('hands a file over in parts, whole and in order', async () => {
  const content = 'a'.repeat(PART_BYTES) + 'b'.repeat(PART_BYTES) + 'é';
  saveFile('backup.json', content);
  await vi.waitFor(() => expect(notice()).toBe('File saved.'));
  expect(calls).toEqual([
    'save_file_open backup.json',
    'save_file_write',
    'save_file_write',
    'save_file_write',
    'save_file_finish',
  ]);
  const bytes = Uint8Array.from(parts.join(''), (char) => char.charCodeAt(0));
  expect(new TextDecoder().decode(bytes)).toBe(content);
  expect(browserClick).not.toHaveBeenCalled();
});

test('writes nothing when the user cancels, and says so in the language of the page', async () => {
  answers.save_file_open = () => false;
  document.documentElement.lang = 'fr';
  saveFile('backup.json', 'content');
  await vi.waitFor(() => expect(notice()).toBe('Annulé : aucun fichier n’a été enregistré.'));
  expect(calls).toEqual(['save_file_open backup.json']);
});

test.each([
  ['save_file_open', 'refused', 'Not saved: the system refused to write there.'],
  ['save_file_write', 'full', 'Not saved: the disk is full.'],
  ['save_file_finish', 'full', 'Not saved: the disk is full.'],
  ['save_file_write', 'no such command', 'The file could not be saved.'],
])('gives the file up and says why when %s fails: %s', async (command, error, message) => {
  answers[command] = () => {
    throw error;
  };
  saveFile('backup.json', 'content');
  await vi.waitFor(() => expect(notice()).toBe(message));
  expect(calls.at(-1)).toBe('save_file_abort');
});

test('saves one file at a time', async () => {
  let choose: (chosen: boolean) => void = () => {};
  answers.save_file_open = () => new Promise<boolean>((resolve) => (choose = resolve));
  saveFile('first.json', '1');
  saveFile('second.json', '2');
  await vi.waitFor(() => expect(calls).toHaveLength(1));
  choose(true);
  await vi.waitFor(() => expect(calls.at(-1)).toBe('save_file_open second.json'));
  expect(calls).toEqual([
    'save_file_open first.json',
    'save_file_write',
    'save_file_finish',
    'save_file_open second.json',
  ]);
  choose(false);
  await vi.waitFor(() => expect(notice()).toContain('Cancelled'));
});

test.each([
  ['data:text/plain;base64,w6k=', 'é'],
  ['data:text/plain,a%20%C3%A9', 'a é'],
])('saves the file of a link the user taps: %s', async (url, content) => {
  document.body.innerHTML = `<a download="file.txt" href="${url}"><b>Save</b></a>`;
  const tap = new MouseEvent('click', { bubbles: true, cancelable: true });
  document.querySelector('b')!.dispatchEvent(tap);
  await vi.waitFor(() => expect(notice()).toBe('File saved.'));
  expect(tap.defaultPrevented).toBe(true);
  expect(calls).toEqual(['save_file_open file.txt', 'save_file_write', 'save_file_finish']);
  const bytes = Uint8Array.from(parts.join(''), (char) => char.charCodeAt(0));
  expect(new TextDecoder().decode(bytes)).toBe(content);
});

test('leaves the link of an SVG to the browser', () => {
  document.body.innerHTML = '<svg><a href="data:,a" download="a.txt"><text>a</text></a></svg>';
  const tap = new MouseEvent('click', { bubbles: true, cancelable: true });
  document.querySelector('text')!.dispatchEvent(tap);
  expect(tap.defaultPrevented).toBe(false);
  expect(calls).toEqual([]);
});

test('leaves every other link to the browser', () => {
  const link = document.createElement('a');
  link.href = 'https://example.com/';
  link.click();
  link.download = 'page.html';
  link.click();
  expect(browserClick).toHaveBeenCalledTimes(2);
  expect(calls).toEqual([]);
});
