import { invoke } from '@tauri-apps/api/core';

/** Where the web app keeps the Hubs the user added (app/ui, services/hubs.svelte.ts). */
export const SAVED_HUBS_KEY = 'harmony-ng.hubs.saved';

function readUrls(text: string): string[] {
  try {
    const hubs: unknown = JSON.parse(text);
    if (!Array.isArray(hubs)) return [];
    return hubs
      .map((hub: { url?: unknown } | null) => hub?.url)
      .filter((url) => typeof url === 'string');
  } catch {
    return [];
  }
}

/** `ws://hub:8089` is on the Hub at `http://hub:8089`; null for anything but a web address. */
function httpOrigin(address: string | URL): string | null {
  try {
    const url = new URL(String(address).replace(/^ws/i, 'http'));
    // The origin of any other address is the text "null", the same for all of them.
    return /^https?:$/.test(url.protocol) ? url.origin : null;
  } catch {
    return null;
  }
}

/**
 * The Hubs the user added, as the native side may reach them. Like it, keeps those added since the
 * app started: the web app deletes its token on a Hub after it forgot the address.
 */
export class SavedHubs {
  private readonly origins = new Set<string>();
  private read: string | null = null;
  private allowed: Promise<void>;

  /** `allowed`: resolves once the app may reach a Hub. */
  constructor(allowed = Promise.resolve()) {
    this.allowed = allowed;
  }

  /** Whether the address is on one of these Hubs. Relative addresses are the app's own files. */
  has(address: string | URL): boolean {
    this.refresh();
    const origin = httpOrigin(address);
    return origin !== null && this.origins.has(origin);
  }

  /** Resolves once the app may reach these Hubs, and the native side knows them. */
  ready(): Promise<void> {
    return this.allowed;
  }

  /** Adds Hubs: the saved ones, or the one the user just typed (the web app's `allowHub`). */
  allow(urls: string[]): Promise<void> {
    for (const url of urls) {
      const origin = httpOrigin(url);
      if (origin !== null) this.origins.add(origin);
    }
    const allowed = invoke<void>('hub_allow', { urls }).catch(() => undefined);
    // Also waits for the earlier calls, which may end after this one.
    this.allowed = Promise.all([this.allowed, allowed]).then(() => undefined);
    return this.allowed;
  }

  private refresh(): void {
    const text = localStorage.getItem(SAVED_HUBS_KEY);
    if (text === this.read) return;
    this.read = text;
    void this.allow(readUrls(text ?? '[]'));
  }
}
