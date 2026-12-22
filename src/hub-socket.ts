import { Channel, invoke } from '@tauri-apps/api/core';
import { newJobId } from './job-id.ts';
import type { SavedHubs } from './saved-hubs.ts';

/** What the native side tells of a socket (src-tauri/src/hub/socket.rs). */
export type SocketEvent =
  | { type: 'open' }
  | { type: 'message'; data: string }
  | { type: 'closed'; code: number; reason: string };

/** The part of `WebSocket` the web app drives (app/ui, services/wsTypes.ts), on the native side. */
export class HubSocket {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSING = 2;
  static readonly CLOSED = 3;

  readyState: number = HubSocket.CONNECTING;
  onopen: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  private readonly id = newJobId();

  constructor(hubs: SavedHubs, url: string | URL) {
    void this.open(hubs, String(url));
  }

  send(text: string): void {
    if (this.readyState === HubSocket.CONNECTING) {
      throw new DOMException('The socket is not open yet', 'InvalidStateError');
    }
    if (this.readyState === HubSocket.OPEN) void invoke('hub_socket_send', { id: this.id, text });
  }

  /** The page hears of its own close at once, with its code, without waiting for the Hub's answer. */
  close(code?: number, reason = ''): void {
    if (code !== undefined && code !== 1000 && !(code >= 3000 && code <= 4999)) {
      throw new DOMException(`A page cannot close with the code ${code}`, 'InvalidAccessError');
    }
    if (new TextEncoder().encode(reason).length > 123) {
      throw new DOMException('The reason is longer than 123 bytes', 'SyntaxError');
    }
    if (this.readyState >= HubSocket.CLOSING) return;
    this.readyState = HubSocket.CLOSING;
    void invoke('hub_socket_close', { id: this.id, code: code ?? null, reason });
    // Later, as a browser does: the caller may still be setting its handlers.
    queueMicrotask(() => this.ended(code ?? 1005, code === undefined ? '' : reason));
  }

  private async open(hubs: SavedHubs, url: string): Promise<void> {
    try {
      const known = hubs.has(url);
      // Also gives the caller the time to set its handlers before a refusal.
      await hubs.ready();
      if (!known) throw new Error('Not a Hub the user added');
      if (this.readyState !== HubSocket.CONNECTING) return;
      const events = new Channel<SocketEvent>((event) => this.handle(event));
      await invoke('hub_socket_open', { id: this.id, url, events });
    } catch {
      this.handle({ type: 'closed', code: 1006, reason: '' });
    }
  }

  private handle(event: SocketEvent): void {
    // The page closed it: it was told so.
    if (this.readyState >= HubSocket.CLOSING) return;
    switch (event.type) {
      case 'open':
        this.readyState = HubSocket.OPEN;
        this.onopen?.(new Event('open'));
        break;
      case 'message':
        this.onmessage?.(new MessageEvent('message', { data: event.data }));
        break;
      case 'closed':
        if (event.code === 1006) this.onerror?.(new Event('error'));
        this.ended(event.code, event.reason);
    }
  }

  private ended(code: number, reason: string): void {
    this.readyState = HubSocket.CLOSED;
    this.onclose?.(new CloseEvent('close', { code, reason, wasClean: code !== 1006 }));
  }
}
