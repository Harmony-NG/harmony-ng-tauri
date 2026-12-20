/**
 * `npm run fake-hub -- [--port 8089] [--password <password>]`, then a line per command:
 * `down`, `up`, `start <activity>`, `off`. Prints each request with its `Origin`.
 */
import { createInterface } from 'node:readline';
import { parseArgs } from 'node:util';
import { FakeHub } from './hub.ts';

const { values } = parseArgs({
  options: { port: { type: 'string', default: '8089' }, password: { type: 'string' } },
});
const port = Number(values.port);
const hub = new FakeHub({
  password: values.password,
  onRequest: ({ method, path, status, headers }) => {
    const { origin = 'none', 'sec-fetch-site': site = 'none', 'user-agent': agent } = headers;
    console.log(
      `${status} ${method} ${path} origin=${origin} sec-fetch-site=${site} ${agent ?? ''}`,
    );
  },
});

const commands: Record<string, (argument: string) => unknown> = {
  down: () => hub.down(),
  up: () => hub.up(port),
  start: (activity) => hub.switchTo(activity),
  off: () => hub.switchTo('-1'),
};

await hub.up(port);
console.log(`A simulated Hub is at http://127.0.0.1:${port}`);
createInterface({ input: process.stdin }).on('line', (line) => {
  const [name, argument = ''] = line.trim().split(/\s+/);
  const command = commands[name];
  if (!command) return console.log(`Commands: ${Object.keys(commands).join(', ')}`);
  void Promise.resolve(command(argument)).then(() => console.log(`> ${line}`));
});
