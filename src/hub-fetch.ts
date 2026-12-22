import { invoke } from '@tauri-apps/api/core';
import { newJobId } from './job-id.ts';
import type { SavedHubs } from './saved-hubs.ts';
import { untilAborted } from './until-aborted.ts';

/** What `hub_request` answers (src-tauri/src/hub/http.rs). */
interface HubResponse {
  status: number;
  headers: [string, string][];
  /** In base64. */
  body: string;
}

function decode(base64: string): Uint8Array<ArrayBuffer> {
  return Uint8Array.from(atob(base64), (char) => char.charCodeAt(0));
}

/** `fetch` for a Hub, as the web app's client uses it: a text body, a signal, no redirect. */
async function requestHub(hubs: SavedHubs, url: string, init: RequestInit): Promise<Response> {
  const { signal, body } = init;
  if (body != null && typeof body !== 'string') {
    throw new TypeError('A request to the Hub takes a text body');
  }
  // As `fetch` would send it: the usual methods in capitals, a content type for a text.
  const { method, headers } = new Request(url, {
    method: init.method,
    headers: init.headers,
    body,
  });
  await hubs.ready();
  signal?.throwIfAborted();

  const id = newJobId();
  const answer = invoke<HubResponse>('hub_request', {
    id,
    request: {
      url,
      method,
      headers: [...headers],
      body: body ?? null,
    },
  }).catch((error: unknown) => {
    // What `fetch` rejects with when there is no answer.
    throw new TypeError(String(error));
  });

  const cancel = () => void invoke('hub_cancel', { id });
  const { status, headers: received, body: content } = await untilAborted(answer, signal, cancel);
  // A Response refuses even an empty body with these.
  const empty = status === 204 || status === 205 || status === 304;
  return new Response(empty ? null : decode(content), { status, headers: received });
}

/**
 * A `fetch` that hands requests to a Hub over to the native side, and the others to `pageFetch`.
 * The web app passes addresses, never a `Request`: one for a Hub would go to `pageFetch`, where the
 * content security policy refuses it.
 */
export function hubFetch(hubs: SavedHubs, pageFetch: typeof fetch): typeof fetch {
  return (input, init) =>
    !(input instanceof Request) && hubs.has(input)
      ? requestHub(hubs, String(input), init ?? {})
      : pageFetch(input, init);
}
