import { invoke } from '@tauri-apps/api/core';
import { showNotice } from './notice.ts';
import { saveMessage, type SaveResult } from './save-messages.ts';

/** Handed over a part at a time, so that a large file is never whole in memory a second time. */
export const PART_BYTES = 256 * 1024;

async function base64(part: Blob): Promise<string> {
  const bytes = new Uint8Array(await part.arrayBuffer());
  let text = '';
  // As many arguments as every engine takes.
  for (let at = 0; at < bytes.length; at += 8192) {
    text += String.fromCharCode(...bytes.subarray(at, at + 8192));
  }
  return btoa(text);
}

/** What a `data:` address holds: the content security policy lets no `fetch` read it. */
function dataFile(url: string): Blob {
  const comma = url.indexOf(',');
  const content = decodeURIComponent(url.slice(comma + 1));
  if (!/;\s*base64$/i.test(url.slice(0, comma))) return new Blob([content]);
  return new Blob([Uint8Array.from(atob(content), (char) => char.charCodeAt(0))]);
}

/** Writes the file where the user chooses; the native side removes one that is not finished. */
async function save(name: string, from: Blob | string): Promise<SaveResult> {
  try {
    const file = typeof from === 'string' ? dataFile(from) : from;
    if (!(await invoke<boolean>('save_file_open', { name }))) return 'cancelled';
    for (let at = 0; at < file.size; at += PART_BYTES) {
      const content = await base64(file.slice(at, at + PART_BYTES));
      await invoke('save_file_write', { content });
    }
    await invoke('save_file_finish');
    return 'saved';
  } catch (error) {
    // Before the next file, whose dialog it would otherwise give up.
    await invoke('save_file_abort').catch(() => {});
    return error === 'full' || error === 'refused' ? error : 'failed';
  }
}

/**
 * Takes over the files the web app hands to the browser's download, by a click on a link to a Blob
 * (app/ui, features/settings/backup/save-file.ts) or a `data:` address: Android's webview drops
 * them, and the others would not ask where to write.
 */
export function saveFiles(): void {
  const files = new Map<string, Blob>();
  const { createObjectURL, revokeObjectURL } = URL;
  const { click } = HTMLAnchorElement.prototype;
  let last = Promise.resolve();

  URL.createObjectURL = (object) => {
    const url = createObjectURL.call(URL, object);
    if (object instanceof Blob) files.set(url, object);
    return url;
  };
  URL.revokeObjectURL = (url) => {
    files.delete(url);
    revokeObjectURL.call(URL, url);
  };

  /** Whether the link gives a file, which is then saved. */
  const take = (link: HTMLAnchorElement): boolean => {
    const { href } = link;
    const file = files.get(href) ?? (href.startsWith('data:') ? href : undefined);
    if (!file || !link.hasAttribute('download')) return false;
    const name = link.download || 'download';
    // One at a time: the native side has one file open.
    last = last.then(async () => showNotice(saveMessage(await save(name, file))));
    return true;
  };

  // A link outside the document, as the web app's, sends its click to nobody else.
  HTMLAnchorElement.prototype.click = function () {
    if (!take(this)) click.call(this);
  };
  // A tap, or an event a script made.
  document.addEventListener(
    'click',
    (event) => {
      const link = event.target instanceof Element && event.target.closest('a');
      // Not the link of an SVG, whose address is no string.
      if (!(link instanceof HTMLAnchorElement) || event.defaultPrevented) return;
      if (take(link)) event.preventDefault();
    },
    true,
  );
}
