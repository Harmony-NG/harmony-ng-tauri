/**
 * A Hub on this computer for trying the app without a real one: the routes and the WebSocket the
 * Remote tab uses, with the Hub's rules on `Origin` and, with a password, its sign-in (the core's
 * docs/API.md and app/ui/tests/e2e). It keeps the headers of every request.
 */
import { createServer, type IncomingMessage, type Server, type ServerResponse } from 'node:http';
import type { AddressInfo, Socket } from 'node:net';
import { WebSocketServer } from 'ws';

export interface Received {
  method: string;
  /** Without the token of a WebSocket's address. */
  path: string;
  headers: IncomingMessage['headers'];
  status: number;
}

export interface FakeHubOptions {
  /** Asks for a sign-in as `admin` with it. */
  password?: string;
  /** How long an activity takes to start or stop. */
  transitionMs?: number;
  onRequest?: (request: Received) => void;
}

const OFF = '-1';
const STOPPED = 0;
const STARTING = 1;
const STARTED = 2;
const STOPPING = 3;

const named = (...names: string[]) => names.map((name) => ({ name }));
const devices = [
  {
    id: '2001',
    name: 'Living Room TV',
    type: 'IR',
    commands: named('PowerToggle', 'DirectionUp', 'DirectionDown', 'DirectionLeft')
      .concat(named('DirectionRight', 'Select', 'Back', 'Home', 'Menu', 'ChannelUp'))
      .concat(named('ChannelDown', 'Play', 'Pause')),
  },
  {
    id: '2002',
    name: 'Amplifier',
    type: 'IR',
    commands: named('PowerToggle', 'VolumeUp', 'VolumeDown', 'Mute'),
  },
];
const activities = [
  { id: '1001', name: 'Watch TV', type: 'WatchTV', order: 1, deviceIds: ['2001', '2002'] },
  { id: '1002', name: 'Listen to Music', type: 'ListenToMusic', order: 2, deviceIds: ['2002'] },
].map((activity) => ({ ...activity, startSequence: [], stopSequence: [] }));

/** The Hub's check (payload/source/http_util.c): an `Origin` has to be its own or a local one. */
function refusesOrigin({ origin, host }: IncomingMessage['headers']): boolean {
  if (origin === undefined) return false;
  const allowed = /^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(origin);
  return !allowed && origin !== `http://${host}`;
}

async function readJson(request: IncomingMessage): Promise<Record<string, unknown>> {
  let text = '';
  for await (const chunk of request) text += chunk;
  return text ? (JSON.parse(text) as Record<string, unknown>) : {};
}

export class FakeHub {
  readonly received: Received[] = [];
  private activity = { activity: OFF, state: STOPPED };
  private seq = 1;
  private lastToken = 0;
  private readonly tokens = new Map<string, string>();
  private readonly connections = new Set<Socket>();
  private readonly sockets = new WebSocketServer({ noServer: true });
  private readonly server: Server;
  private readonly options: FakeHubOptions;
  private transition: NodeJS.Timeout | undefined;

  constructor(options: FakeHubOptions = {}) {
    this.options = options;
    this.server = createServer((request, response) => void this.answer(request, response));
    this.server.on('connection', (socket) => {
      this.connections.add(socket);
      socket.on('close', () => this.connections.delete(socket));
    });
    this.server.on('upgrade', (request, socket, head) => {
      const url = new URL(request.url ?? '/', 'http://hub');
      const refused = refusesOrigin(request.headers);
      const signedIn = this.accepts(url.searchParams.get('token'));
      this.record(request, refused ? 403 : signedIn ? 101 : 401);
      // Like the Hub: no answer to another site's page, a 401 without a token.
      if (refused) return void socket.destroy();
      if (!signedIn) return void socket.end('HTTP/1.1 401 Unauthorized\r\n\r\n');
      this.sockets.handleUpgrade(request, socket, head, (client) => {
        client.on('message', (data) => {
          const { action, activity, msgId } = JSON.parse(String(data)) as Record<string, unknown>;
          client.send(JSON.stringify({ type: action === 'ping' ? 'pong' : 'ack', action, msgId }));
          if (action === 'start_activity') this.switchTo(String(activity));
          if (action === 'stop_activity') this.switchTo(OFF);
        });
        client.send(JSON.stringify(this.snapshot()));
      });
    });
  }

  get port(): number {
    return (this.server.address() as AddressInfo).port;
  }

  /** On the network; the port of a Hub that comes back has to be named again. */
  up(port = 0): Promise<void> {
    return new Promise((resolve) => this.server.listen(port, '127.0.0.1', resolve));
  }

  /** Off the network at once, as when its power is cut. It keeps its state. */
  down(): Promise<void> {
    return new Promise((resolve) => {
      this.server.close(() => resolve());
      for (const connection of this.connections) connection.destroy();
    });
  }

  /** Starts an activity, or turns everything off, as from a physical remote. */
  switchTo(activity: string): void {
    clearTimeout(this.transition);
    const starting = activity !== OFF;
    this.setActivity(activity, starting ? STARTING : STOPPING);
    this.transition = setTimeout(
      () => this.setActivity(activity, starting ? STARTED : STOPPED),
      this.options.transitionMs ?? 1500,
    );
  }

  private setActivity(activity: string, state: number): void {
    this.activity = { activity, state };
    this.seq += 1;
    const event = JSON.stringify({ ...this.activityState(), seq: this.seq });
    for (const client of this.sockets.clients) client.send(event);
  }

  private activityState() {
    const busy = this.activity.state === STARTING || this.activity.state === STOPPING;
    return { type: 'activity_state', ...this.activity, busy, sending: busy, queued: null };
  }

  private snapshot() {
    return {
      type: 'snapshot',
      hub: {
        hub_name: 'Test Hub',
        hub_id: 'hub-1',
        version: '4.0.1',
        api_version: 2,
        capabilities: ['events', 'snapshot', 'sleep_timer'],
        auth_enabled: this.options.password !== undefined,
        updating: false,
        update_state: 'idle',
        ir_capture: false,
      },
      activity_state: this.activityState(),
      bt_status: null,
      rf_status: null,
      mqtt_status: null,
      sleep_timer: null,
      config: { files: {} },
      seq: this.seq,
      ts: 1,
    };
  }

  private accepts(token: string | null | undefined): boolean {
    return this.options.password === undefined || (token != null && this.tokens.has(token));
  }

  private newToken(prefix: string): { id: string; token: string } {
    this.lastToken += 1;
    const id = `tok_${this.lastToken}`;
    const token = `${prefix}_${this.lastToken}`;
    this.tokens.set(token, id);
    return { id, token };
  }

  private record(request: IncomingMessage, status: number): void {
    const { method = '', url = '', headers } = request;
    const received = { method, path: url.replace(/token=[^&]+/, 'token=…'), headers, status };
    this.received.push(received);
    this.options.onRequest?.(received);
  }

  private async answer(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const body = await readJson(request);
    const [status, json] = refusesOrigin(request.headers)
      ? [403, { ok: false, error: 'Forbidden: cross-site request' }]
      : this.route(request, body);
    this.record(request, status);
    const headers = { 'Content-Type': 'application/json', Connection: 'close' };
    response.writeHead(status, headers).end(JSON.stringify(json));
  }

  private route(request: IncomingMessage, body: Record<string, unknown>): [number, unknown] {
    const url = new URL(request.url ?? '/', 'http://hub');
    const token = request.headers.authorization?.replace(/^Bearer /, '');
    const key = `${request.method} ${url.pathname}`;
    const account = { username: 'admin', role: 'admin' };

    if (key === 'GET /health') {
      return [200, { status: 'ok', service: 'hub_daemon', version: '4.0.1' }];
    }
    if (key === 'POST /api/auth/token') {
      const { password } = this.options;
      if (password !== undefined && (body.username !== 'admin' || body.password !== password)) {
        return [401, { ok: false, error: 'Invalid username or password' }];
      }
      const { token: session } = this.newToken('hht');
      const times = { token_type: 'Bearer', expires_in: 86400 };
      return [200, { ok: true, access_token: session, ...times, ...account }];
    }
    if (!this.accepts(token)) return [401, { ok: false, error: 'Unauthorized' }];

    switch (key) {
      case 'GET /export/bundle':
        return [200, { devices, activities, hub_id: 'hub-1' }];
      case 'GET /export/devices':
        return [200, devices];
      case 'GET /api/auth/me': {
        const auth = this.options.password !== undefined;
        return [200, { ok: true, auth_enabled: auth, authenticated: true, ...account }];
      }
      case 'POST /api/auth/tokens': {
        const { name, role } = body;
        return [200, { ok: true, name, role, ...this.newToken('pat') }];
      }
      case 'DELETE /api/auth/tokens': {
        const id = url.searchParams.get('id');
        for (const [secret, known] of this.tokens) if (known === id) this.tokens.delete(secret);
        return [200, { ok: true }];
      }
      case 'POST /api/auth/logout':
        if (token) this.tokens.delete(token);
        return [200, { ok: true }];
      case 'GET /api/status':
      case 'GET /api/settings':
        return [200, { ok: true, hub_name: 'Test Hub', dry_run: false }];
      case 'GET /api/activities': {
        const { activity, state } = this.activity;
        return [200, { activities, currentId: activity, state }];
      }
      case 'GET /api/inventory':
        return [200, { devices }];
      case 'POST /api/activity-start':
        this.switchTo(String(body.activity));
        return [200, { success: true, state: 'starting' }];
      case 'POST /api/activity-stop':
        this.switchTo(OFF);
        return [200, { success: true, state: 'stopping' }];
      default:
        return [200, { ok: true, success: true }];
    }
  }
}
