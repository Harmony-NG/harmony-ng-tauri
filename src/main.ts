/**
 * Runs in the webview before the web app's own scripts (src-tauri/src/lib.rs). The web app reaches
 * its Hub through the page's `fetch` and `WebSocket`: for a Hub the user added, both now go through
 * the native side, which sends no `Origin`. Everything else keeps the webview's own, which the
 * content security policy limits to the app's files, Tauri and the online catalogues.
 */
import { invoke } from '@tauri-apps/api/core';
import { findHubs } from './find-hubs.ts';
import { hubFetch } from './hub-fetch.ts';
import { HubSocket } from './hub-socket.ts';
import { page } from './job-id.ts';
import { SavedHubs } from './saved-hubs.ts';

// Ends what the page before a reload left open.
void invoke('hub_page', { page });

const hubs = new SavedHubs();

globalThis.fetch = hubFetch(hubs, globalThis.fetch.bind(globalThis));
globalThis.WebSocket = class extends HubSocket {
  constructor(url: string | URL) {
    super(hubs, url);
  }
} as unknown as typeof WebSocket;

// What the web app asks of a wrapped app (app/ui, services/platform.ts).
Object.assign(globalThis, {
  __HARMONY_NG_SHELL__: { allowHub: (url: string) => hubs.allow([url]), findHubs },
});
