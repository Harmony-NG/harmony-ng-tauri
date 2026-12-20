import { invoke } from '@tauri-apps/api/core';

/** A Hub announced on the network (src-tauri/src/discovery.rs), as app/ui lists the Hubs found. */
export interface FoundHub {
  url: string;
  host: string;
  name: string | null;
  version?: string;
}

/** The Hubs announced on the network; rejects with the signal's reason once it is aborted. */
export async function findHubs(signal?: AbortSignal): Promise<FoundHub[]> {
  signal?.throwIfAborted();
  const found =
    invoke<{ url: string; host: string; name: string | null; version: string | null }[]>(
      'hub_discover',
    );
  const aborted = new Promise<never>((_, reject) =>
    signal?.addEventListener('abort', () => reject(signal.reason), { once: true }),
  );
  const hubs = await Promise.race([found, aborted]);
  return hubs.map(({ version, ...hub }) => (version === null ? hub : { ...hub, version }));
}
