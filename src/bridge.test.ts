import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { findHubs } from './find-hubs.ts';
import { hubFetch } from './hub-fetch.ts';
import { HubSocket, type SocketEvent } from './hub-socket.ts';
import { SAVED_HUBS_KEY, SavedHubs } from './saved-hubs.ts';
import { untilAborted } from './until-aborted.ts';

const HUB = 'http://192.168.1.20:8089';

interface Call {
  command: string;
  args: Record<string, unknown>;
}

/** The commands the native side got; `answers` says what each returns. */
let calls: Call[];
let answers: Record<string, (args: Record<string, unknown>) => unknown>;

const save = (...urls: string[]) =>
  localStorage.setItem(
    SAVED_HUBS_KEY,
    JSON.stringify(urls.map((url, index) => ({ id: `hub-${index}`, name: 'Hub', url }))),
  );
const sent = (command: string) => calls.filter((call) => call.command === command);

beforeEach(() => {
  calls = [];
  answers = {};
  mockIPC((command, args) => {
    calls.push({ command, args: args as Record<string, unknown> });
    return answers[command]?.(args as Record<string, unknown>);
  });
});

afterEach(() => {
  clearMocks();
  localStorage.clear();
});

describe('newJobId', () => {
  test('differs from one page to the next', async () => {
    const first = (await import('./job-id.ts')).newJobId();
    vi.resetModules();
    const next = (await import('./job-id.ts')).newJobId();
    expect([first.serial, next.serial]).toEqual([1, 1]);
    expect(next.page).not.toBe(first.page);
  });
});

describe('SavedHubs', () => {
  test('knows the Hubs the web app saved, and tells the native side before they are used', async () => {
    const hubs = new SavedHubs();
    expect(hubs.has(`${HUB}/health`)).toBe(false);

    save(HUB, 'https://hub.example.com');
    expect(hubs.has(`${HUB}/health`)).toBe(true);
    expect(hubs.has('ws://192.168.1.20:8089/ws?token=t')).toBe(true);
    expect(hubs.has('wss://hub.example.com/ws')).toBe(true);
    await hubs.ready();
    expect(sent('hub_allow').at(-1)?.args).toEqual({ urls: [HUB, 'https://hub.example.com'] });
  });

  test('knows the Hub the user just typed, before it is saved', async () => {
    const hubs = new SavedHubs();
    await hubs.allow([HUB]);
    expect(hubs.has(`${HUB}/health`)).toBe(true);
    expect(sent('hub_allow')[0].args).toEqual({ urls: [HUB] });
  });

  test('is not ready before the app may reach the local network', async () => {
    let allow = () => {};
    answers.hub_request = () => ({ status: 204, headers: [], body: '' });
    const hubs = new SavedHubs(new Promise((resolve) => (allow = resolve)));
    save(HUB);
    void hubFetch(hubs, fetch)(`${HUB}/health`);
    void new HubSocket(hubs, 'ws://192.168.1.20:8089/ws');
    await new Promise((resolve) => setTimeout(resolve));
    expect([...sent('hub_request'), ...sent('hub_socket_open')]).toEqual([]);

    allow();
    await vi.waitFor(() => expect(sent('hub_socket_open')).toHaveLength(1));
    expect(sent('hub_request')).toHaveLength(1);
  });

  test('leaves every other address out', () => {
    save(HUB);
    const hubs = new SavedHubs();
    for (const url of ['licenses.txt', '/api/auth/me', 'http://192.168.1.21:8089/health']) {
      expect(hubs.has(url), url).toBe(false);
    }
    expect(hubs.has(`https://192.168.1.20:8089/health`)).toBe(false);
  });

  test.each([
    'http://192.168.1.20:8089/',
    'HTTP://192.168.1.20:8089',
    'http://192.168.1.20:8089/index.html',
  ])('knows the Hub of %s by its origin', (url) => {
    const hubs = new SavedHubs();
    void hubs.allow([url]);
    expect(hubs.has(`${HUB}/health`)).toBe(true);
  });

  test('knows a Hub on the default port', () => {
    const hubs = new SavedHubs();
    void hubs.allow(['https://Hub.example.com:443']);
    expect(hubs.has('wss://hub.example.com/ws')).toBe(true);
  });

  test('is ready once every Hub is allowed, whichever call ends last', async () => {
    let allowFirst: () => void = () => {};
    answers.hub_allow = ({ urls }) =>
      (urls as string[])[0] === HUB
        ? new Promise<void>((resolve) => (allowFirst = resolve))
        : undefined;
    const hubs = new SavedHubs();
    void hubs.allow([HUB]);
    await vi.waitFor(() => expect(sent('hub_allow')).toHaveLength(1));
    void hubs.allow(['https://hub.example.com']);

    let ready = false;
    const done = hubs.ready().then(() => (ready = true));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(ready).toBe(false);
    allowFirst();
    await done;
  });

  test('takes only web addresses for Hubs', () => {
    save('data:text/plain,damaged');
    const hubs = new SavedHubs();
    expect(hubs.has('data:image/png;base64,AAAA')).toBe(false);
  });

  test('keeps a removed Hub, whose token is still to delete', () => {
    save(HUB);
    const hubs = new SavedHubs();
    expect(hubs.has(HUB)).toBe(true);
    save();
    expect(hubs.has(HUB)).toBe(true);
  });

  test.each(['nonsense', '{}', '[null, 1, {"url": 2}]'])('reads %s as no Hub', (text) => {
    localStorage.setItem(SAVED_HUBS_KEY, text);
    expect(new SavedHubs().has(HUB)).toBe(false);
  });
});

describe('hubFetch', () => {
  const pageFetch = vi.fn<typeof fetch>();
  let fetchHub: typeof fetch;

  beforeEach(() => {
    pageFetch.mockReset().mockResolvedValue(new Response('page'));
    save(HUB);
    fetchHub = hubFetch(new SavedHubs(), pageFetch);
  });

  test('sends a request to a Hub natively and gives its answer', async () => {
    answers.hub_request = () => ({
      status: 401,
      headers: [['content-type', 'application/json']],
      body: btoa('{"ok":false}'),
    });
    const response = await fetchHub(`${HUB}/api/auth/me`, {
      method: 'post',
      headers: { Authorization: 'Bearer pat_1' },
      body: '{}',
    });

    expect(pageFetch).not.toHaveBeenCalled();
    expect(calls.map(({ command }) => command)).toEqual(['hub_allow', 'hub_request']);
    expect(calls[1].args.request).toEqual({
      url: `${HUB}/api/auth/me`,
      method: 'POST',
      headers: [
        ['authorization', 'Bearer pat_1'],
        ['content-type', 'text/plain;charset=UTF-8'],
      ],
      body: '{}',
    });
    expect(response.status).toBe(401);
    expect(response.headers.get('content-type')).toBe('application/json');
    expect(await response.json()).toEqual({ ok: false });
  });

  test('keeps the bytes of a file', async () => {
    const bytes = [0, 137, 255];
    const body = btoa(String.fromCharCode(...bytes));
    answers.hub_request = () => ({ status: 200, headers: [], body });
    const response = await fetchHub(`${HUB}/assets/icon.png`);
    expect([...new Uint8Array(await response.arrayBuffer())]).toEqual(bytes);
  });

  test.each([204, 205, 304])('gives a %i answer, which has no body', async (status) => {
    answers.hub_request = () => ({ status, headers: [], body: '' });
    expect((await fetchHub(`${HUB}/api/x`)).status).toBe(status);
  });

  test('leaves the app files and other addresses to the page', async () => {
    const init = { cache: 'no-cache' } as const;
    for (const url of ['licenses.txt', 'ipc://localhost/hub_allow', 'http://192.168.1.7:8089/']) {
      await fetchHub(url, init);
      expect(pageFetch).toHaveBeenLastCalledWith(url, init);
    }
    expect(sent('hub_request')).toEqual([]);
  });

  test('rejects like fetch when the Hub does not answer', async () => {
    answers.hub_request = () => Promise.reject('the Hub cannot be reached');
    await expect(fetchHub(`${HUB}/health`)).rejects.toThrow(TypeError);
  });

  test('cancels the native request when the caller aborts', async () => {
    answers.hub_request = () => new Promise(() => {});
    const controller = new AbortController();
    const answer = fetchHub(`${HUB}/health`, { signal: controller.signal });
    await vi.waitFor(() => expect(sent('hub_request')).toHaveLength(1));
    controller.abort();

    await expect(answer).rejects.toMatchObject({ name: 'AbortError' });
    expect(sent('hub_cancel')[0].args).toEqual({ id: sent('hub_request')[0].args.id });
  });

  test('sends nothing when the signal is aborted already', async () => {
    const answer = fetchHub(`${HUB}/health`, { signal: AbortSignal.abort() });
    await expect(answer).rejects.toMatchObject({ name: 'AbortError' });
    expect(sent('hub_request')).toEqual([]);
  });
});

describe('HubSocket', () => {
  /** A socket, what it told the page, and the native side's way to it once it is opened. */
  async function connect(url = 'ws://192.168.1.20:8089/ws?token=pat_1') {
    const socket = new HubSocket(new SavedHubs(), url);
    const heard: unknown[] = [];
    socket.onopen = () => heard.push('open');
    socket.onmessage = ({ data }) => heard.push(data);
    socket.onerror = () => heard.push('error');
    socket.onclose = ({ code, reason }) => heard.push([code, reason]);
    await vi.waitFor(() =>
      expect(sent('hub_socket_open').length + heard.length).toBeGreaterThan(0),
    );
    const channel = sent('hub_socket_open')[0]?.args.events as
      { onmessage: (event: SocketEvent) => void } | undefined;
    return { socket, heard, tell: (event: SocketEvent) => channel!.onmessage(event) };
  }

  beforeEach(() => save(HUB));

  test('opens, hears frames and sends them', async () => {
    const { socket, heard, tell } = await connect();
    expect(() => socket.send('early')).toThrow(DOMException);
    tell({ type: 'open' });
    tell({ type: 'message', data: '{"type":"snapshot"}' });
    socket.send('{"action":"ping"}');

    const { id } = sent('hub_socket_open')[0].args;
    expect(socket.readyState).toBe(HubSocket.OPEN);
    expect(heard).toEqual(['open', '{"type":"snapshot"}']);
    expect(sent('hub_socket_send')[0].args).toEqual({ id, text: '{"action":"ping"}' });
  });

  test('tells a connection lost from one the Hub closed', async () => {
    const lost = await connect();
    lost.tell({ type: 'closed', code: 1006, reason: '' });
    expect(lost.heard).toEqual(['error', [1006, '']]);
    expect(lost.socket.readyState).toBe(HubSocket.CLOSED);

    calls = [];
    const closed = await connect();
    closed.tell({ type: 'closed', code: 1001, reason: 'restart' });
    expect(closed.heard).toEqual([[1001, 'restart']]);
  });

  test('closes with the code and reason the page gives', async () => {
    const { socket, heard, tell } = await connect();
    tell({ type: 'open' });
    socket.close(1000, 'done');
    await vi.waitFor(() => expect(heard).toEqual(['open', [1000, 'done']]));
    const { id } = sent('hub_socket_open')[0].args;
    expect(sent('hub_socket_close')[0].args).toEqual({ id, code: 1000, reason: 'done' });
  });

  test.each([
    [1005, '', 'InvalidAccessError'],
    [2999, '', 'InvalidAccessError'],
    [1000, 'é'.repeat(62), 'SyntaxError'],
  ])(
    'refuses to close with %i and a reason of "%s", as a browser does',
    async (code, reason, name) => {
      const { socket } = await connect();
      expect(() => socket.close(code, reason)).toThrow(expect.objectContaining({ name }));
      expect(sent('hub_socket_close')).toEqual([]);
      socket.close(3000, 'é'.repeat(61));
      expect(sent('hub_socket_close')).toHaveLength(1);
    },
  );

  test('says nothing more once the page closed it', async () => {
    const { socket, heard, tell } = await connect();
    tell({ type: 'open' });
    socket.close();
    tell({ type: 'message', data: 'late' });
    await vi.waitFor(() => expect(heard).toEqual(['open', [1005, '']]));
    expect(sent('hub_socket_close')).toHaveLength(1);
  });

  test('fails for an address that is not a Hub of the user', async () => {
    const { heard } = await connect('ws://192.168.1.21:8089/ws?token=pat_1');
    expect(heard).toEqual(['error', [1006, '']]);
    expect(sent('hub_socket_open')).toEqual([]);
  });
});

describe('findHubs', () => {
  test('lists the Hubs the native side found', async () => {
    answers.hub_discover = () => [
      { url: HUB, host: '192.168.1.20', name: 'Den', version: '4.0.1' },
      { url: 'http://192.168.1.21:8089', host: '192.168.1.21', name: null, version: null },
    ];
    expect(await findHubs()).toEqual([
      { url: HUB, host: '192.168.1.20', name: 'Den', version: '4.0.1' },
      { url: 'http://192.168.1.21:8089', host: '192.168.1.21', name: null },
    ]);
  });

  test('leaves nothing on the signal after the answer', async () => {
    answers.hub_discover = () => [];
    const { signal } = new AbortController();
    const removed = vi.spyOn(signal, 'removeEventListener');
    await findHubs(signal);
    expect(removed).toHaveBeenCalledOnce();
  });

  test('stops waiting once the search is cancelled', async () => {
    answers.hub_discover = () => new Promise(() => {});
    const controller = new AbortController();
    const found = findHubs(controller.signal);
    controller.abort();
    await expect(found).rejects.toMatchObject({ name: 'AbortError' });
  });
});

describe('untilAborted', () => {
  test('leaves nothing on the signal once the work is done, or has failed', async () => {
    const { signal } = new AbortController();
    const added = vi.spyOn(signal, 'addEventListener');
    const removed = vi.spyOn(signal, 'removeEventListener');
    await untilAborted(Promise.resolve(1), signal);
    await expect(untilAborted(Promise.reject(new Error('off')), signal)).rejects.toThrow('off');
    const listeners = (calls: unknown[][]) => calls.map(([, listener]) => listener);
    expect(listeners(added.mock.calls)).toHaveLength(2);
    expect(listeners(removed.mock.calls)).toEqual(listeners(added.mock.calls));
  });
});
