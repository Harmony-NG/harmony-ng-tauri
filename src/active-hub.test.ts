import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { followActiveHub } from './active-hub.ts';
import { SAVED_HUBS_KEY, SavedHubs } from './saved-hubs.ts';

const DEN = { id: 'hub-1', name: 'Den', url: 'http://192.168.1.20:8089' };
const { setItem, removeItem, clear } = Storage.prototype;
let calls: [string, unknown][];
const told = () => calls.filter(([command]) => command === 'tray_follow').map(([, args]) => args);

beforeEach(async () => {
  mockIPC((command, args) => void calls.push([command, args]));
  calls = [];
  document.documentElement.lang = 'en';
  // The page of the test before still follows its language.
  await new Promise((resolve) => setTimeout(resolve));
  calls = [];
});

afterEach(() => {
  Object.assign(Storage.prototype, { setItem, removeItem, clear });
  localStorage.clear();
  clearMocks();
});

test('tells the active Hub, once it is allowed, then each change of it', async () => {
  followActiveHub(new SavedHubs());
  await vi.waitFor(() => expect(told()).toEqual([{ hub: null, language: 'en' }]));

  calls = [];
  localStorage.setItem(SAVED_HUBS_KEY, JSON.stringify([DEN]));
  localStorage.setItem('harmony-ng.session.token.hub-1', 'pat_1');
  localStorage.setItem('harmony-ng.hubs.active', 'hub-1');
  const hub = { name: 'Den', url: DEN.url, token: 'pat_1' };
  await vi.waitFor(() => expect(told()).toEqual([{ hub, language: 'en' }]));
  expect(calls[0]).toEqual(['hub_allow', { urls: [DEN.url] }]);

  localStorage.setItem('harmony-ng.theme', 'dark');
  localStorage.removeItem('harmony-ng.session.token.hub-1');
  await vi.waitFor(() => expect(told()).toHaveLength(2));
  expect(told()[1]).toEqual({ hub: { ...hub, token: null }, language: 'en' });
});

test('forgets the Hub and its token when the storage is cleared', async () => {
  localStorage.setItem(SAVED_HUBS_KEY, JSON.stringify([DEN]));
  localStorage.setItem('harmony-ng.hubs.active', 'hub-1');
  followActiveHub(new SavedHubs());
  await vi.waitFor(() => expect(told()).toHaveLength(1));
  localStorage.clear();
  await vi.waitFor(() => expect(told().at(-1)).toEqual({ hub: null, language: 'en' }));
});

test('tells the language of the page when it changes', async () => {
  followActiveHub(new SavedHubs());
  document.documentElement.lang = 'fr';
  await vi.waitFor(() => expect(told().at(-1)).toEqual({ hub: null, language: 'fr' }));
});

test('takes a damaged list for no Hub', async () => {
  localStorage.setItem(SAVED_HUBS_KEY, 'nonsense');
  followActiveHub(new SavedHubs());
  await vi.waitFor(() => expect(told()).toEqual([{ hub: null, language: 'en' }]));
});
