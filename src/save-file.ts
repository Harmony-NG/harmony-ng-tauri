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

/** Writes the file where the user chooses; the native side removes one that is not finished. */
async function save(name: string, file: Blob): Promise<SaveResult> {
  try {
    if (!(await invoke<boolean>('save_file_open', { name }))) return 'cancelled';
    for (let at = 0; at < file.size; at += PART_BYTES) {
      const content = await base64(file.slice(at, at + PART_BYTES));
      await invoke('save_file_write', { content });
    }
    await invoke('save_file_finish');
    return 'saved';
  } catch (error) {
    void invoke('save_file_abort');
    return error === 'full' || error === 'refused' ? error : 'failed';
  }
}

/**
 * Takes over the files the web app hands to the browser's download, by a click on a link to a Blob
 * (app/ui, features/settings/backup/save-file.ts): Android's webview drops them, and the others
 * would not ask where to write.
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
  HTMLAnchorElement.prototype.click = function () {
    const file = this.download ? files.get(this.href) : undefined;
    if (!file) return click.call(this);
    const { download } = this;
    // One at a time: the native side has one file open.
    last = last.then(async () => showNotice(saveMessage(await save(download, file))));
  };
}
