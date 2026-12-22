// Fetches the core repository at the ref pinned in core.json and builds its web app, unchanged,
// into .core/app/ui/dist, which tauri.conf.json bundles. Does nothing when that ref is built already.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const { repository, ref } = JSON.parse(readFileSync(join(root, 'core.json'), 'utf8'));
const checkout = join(root, '.core');
const ui = join(checkout, 'app/ui');
const stamp = join(checkout, '.built-ref');

function run(command, args, cwd) {
  // npm is a .cmd file on Windows, which only a shell starts.
  const shell = command === 'npm' && process.platform === 'win32';
  execFileSync(command, args, { cwd, stdio: 'inherit', shell });
}

// While core.json names a commit, hng-core comes from the same one, through Cargo: its lock file has
// to agree. A release tag (`ui-v…`) stands alone, as hng-core has tags of its own.
const lock = readFileSync(join(root, 'src-tauri/Cargo.lock'), 'utf8');
const locked = /name = "hng-core"\r?\n[^\r\n]*\r?\nsource = "git\+[^#]*#([0-9a-f]+)"/.exec(
  lock,
)?.[1];
if (/^[0-9a-f]{40}$/.test(ref) && locked !== ref) {
  throw new Error(`src-tauri/Cargo.lock has hng-core at ${locked}, core.json names ${ref}`);
}

const pin = `${repository} ${ref}`;
if (existsSync(stamp) && readFileSync(stamp, 'utf8') === pin) {
  console.log(`app/ui is built already from ${ref}`);
} else {
  rmSync(checkout, { recursive: true, force: true });
  mkdirSync(checkout);
  run('git', ['init', '--quiet'], checkout);
  run('git', ['sparse-checkout', 'set', 'app/ui'], checkout);
  run('git', ['fetch', '--quiet', '--depth=1', '--filter=blob:none', repository, ref], checkout);
  run('git', ['-c', 'advice.detachedHead=false', 'checkout', '--quiet', 'FETCH_HEAD'], checkout);
  run('npm', ['ci', '--no-audit', '--no-fund'], ui);
  run('npm', ['run', 'build'], ui);
  writeFileSync(stamp, pin);
}
