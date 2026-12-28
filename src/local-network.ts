import { networkMessage } from './local-network-messages.ts';

/** Provided by LocalNetwork.kt, on Android only. */
export interface LocalNetwork {
  isAllowed(): boolean;
  ask(): void;
}

/** Covers the web app, which is not to be used yet, and says why. */
function explain(network: LocalNetwork): void {
  const screen = document.createElement('dialog');
  screen.style.cssText = `
    position: fixed; inset: 0; box-sizing: border-box; width: 100%; height: 100%;
    max-width: none; max-height: none; margin: 0; padding: var(--space-5); border: 0;
    display: grid; place-content: center; justify-items: center; gap: var(--space-5);
    background: var(--canvas); color: var(--text);
    font-family: var(--font-sans); font-size: var(--size-body); text-align: center;`;
  const reason = document.createElement('p');
  reason.style.cssText = 'max-width: 480px; margin: 0;';
  const allow = document.createElement('button');
  allow.style.cssText = `
    min-height: var(--touch-min); padding: 0 var(--space-5); border: 0;
    border-radius: var(--radius-full); background: var(--primary); color: var(--on-primary);
    font: inherit; font-weight: 500;`;
  allow.addEventListener('click', () => network.ask());
  // Escape would close it.
  screen.addEventListener('cancel', (event) => event.preventDefault());
  screen.append(reason, allow);

  const write = () => {
    const message = networkMessage();
    reason.textContent = message.reason;
    allow.textContent = message.allow;
  };
  write();
  // The web app names its language once it has loaded it.
  new MutationObserver(write).observe(document.documentElement, { attributeFilter: ['lang'] });
  document.body.append(screen);
  screen.showModal();
}

/**
 * Resolves if the app may reach the local network, always so without `network`. Else never does,
 * and tells the user: LocalNetwork.kt loads the page again once the user allows it.
 */
export async function localNetworkAllowed(network?: LocalNetwork): Promise<void> {
  if (!network || network.isAllowed()) return;
  document.addEventListener('DOMContentLoaded', () => explain(network));
  await new Promise(() => {});
}
