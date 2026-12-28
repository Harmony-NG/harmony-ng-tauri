/**
 * Runs in the webview before the web app's own scripts (src-tauri/src/lib.rs). The web app reaches
 * its Hub through the page's `fetch` and `WebSocket`: for a Hub the user added, both now go through
 * the native side, which sends no `Origin`. Everything else keeps the webview's own, which the
 * content security policy limits to the app's files, Tauri and the online catalogues.
 */
import { invoke } from '@tauri-apps/api/core';
import { followActiveHub } from './active-hub.ts';
import { closeOverlay } from './back.ts';
import { followCanvas } from './canvas.ts';
import { findHubs } from './find-hubs.ts';
import { hubFetch } from './hub-fetch.ts';
import { HubSocket } from './hub-socket.ts';
import { page } from './job-id.ts';
import { localNetworkAllowed, type LocalNetwork } from './local-network.ts';
import { feelKeys, followRemote, pressVolumeKey } from './remote.ts';
import { SavedHubs } from './saved-hubs.ts';
import { saveFiles } from './save-file.ts';

// Ends what the page before a reload left open.
void invoke('hub_page', { page });
void invoke('save_file_abort');

saveFiles();

const { harmonyNgNetwork } = globalThis as { harmonyNgNetwork?: LocalNetwork };
const networkAllowed = localNetworkAllowed(harmonyNgNetwork);
const hubs = new SavedHubs(networkAllowed);

globalThis.fetch = hubFetch(hubs, globalThis.fetch.bind(globalThis));
globalThis.WebSocket = class extends HubSocket {
  constructor(url: string | URL) {
    super(hubs, url);
  }
} as unknown as typeof WebSocket;

// What the web app asks of a wrapped app (app/ui, services/platform.ts).
Object.assign(globalThis, {
  __HARMONY_NG_SHELL__: {
    allowHub: (url: string) => hubs.allow([url]),
    findHubs: (signal?: AbortSignal) => networkAllowed.then(() => findHubs(signal)),
  },
  // What MainActivity.kt and RemoteKeys.kt ask on Android.
  __HARMONY_NG_BACK__: closeOverlay,
  __HARMONY_NG_VOLUME__: pressVolumeKey,
});

// For the tray menu, which Android does not have: the build leaves this out there.
if (import.meta.env.TAURI_ENV_PLATFORM !== 'android') followActiveHub(hubs);

// Provided by MainActivity.kt and RemoteKeys.kt, on Android only.
const { harmonyNgActivity, harmonyNgRemote } = globalThis as {
  harmonyNgActivity?: { showCanvas(red: number, green: number, blue: number): void };
  harmonyNgRemote?: { showRemote(shown: boolean): void; tick(): void };
};
if (harmonyNgActivity) followCanvas((...color) => harmonyNgActivity.showCanvas(...color));
if (harmonyNgRemote) {
  followRemote((shown) => harmonyNgRemote.showRemote(shown));
  feelKeys(() => harmonyNgRemote.tick());
}
