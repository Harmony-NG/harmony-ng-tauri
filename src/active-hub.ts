import { invoke } from '@tauri-apps/api/core';
import { SAVED_HUBS_KEY, type SavedHubs } from './saved-hubs.ts';

/** Where the web app keeps the active Hub's id and each Hub's token (app/ui, lib/services). */
const ACTIVE_HUB_KEY = 'harmony-ng.hubs.active';
const TOKEN_KEY = 'harmony-ng.session.token';

/** The Hub the web app controls, as `tray_follow` takes it (src-tauri/src/tray). */
function readActiveHub(): { name: string; url: string; token: string | null } | null {
  const id = localStorage.getItem(ACTIVE_HUB_KEY);
  try {
    const saved = JSON.parse(localStorage.getItem(SAVED_HUBS_KEY) ?? '[]') as {
      id: string;
      name: string;
      url: string;
    }[];
    const hub = saved.find((hub) => hub.id === id);
    if (!hub) return null;
    return { name: hub.name, url: hub.url, token: localStorage.getItem(`${TOKEN_KEY}.${id}`) };
  } catch {
    return null;
  }
}

/**
 * Tells the tray menu which Hub is active, with its token, and the page's language, now and after
 * each change. A page hears nothing of what it stores itself, hence the replaced methods.
 */
export function followActiveHub(hubs: SavedHubs): void {
  let last = '';
  let told = Promise.resolve();
  const tell = () => {
    const state = { hub: readActiveHub(), language: document.documentElement?.lang ?? '' };
    const text = JSON.stringify(state);
    if (text === last) return;
    last = text;
    // Notices the Hubs saved since, and lets the native side know them first.
    if (state.hub) hubs.has(state.hub.url);
    const known = hubs.ready();
    // One after the other: calls may overtake each other.
    told = told
      .then(() => known)
      .then(() => invoke<void>('tray_follow', state))
      .catch(() => undefined);
  };

  // The web app stores only through these methods (app/ui, services/storage.ts).
  for (const method of ['setItem', 'removeItem', 'clear'] as const) {
    const store = Storage.prototype[method] as (...args: string[]) => void;
    Storage.prototype[method] = function (...args: string[]) {
      store.apply(this, args);
      // Later: a change of Hub is several of these.
      queueMicrotask(tell);
    };
  }
  // Not on <html>, which may not be there yet.
  new MutationObserver(tell).observe(document, { attributeFilter: ['lang'], subtree: true });
  tell();
}
