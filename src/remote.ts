/** The keypad of the running activity's remote (app/ui, features/remote/RunningRemote.svelte). */
const keypad = () => document.querySelector('.running .keypad');

/**
 * Says whether the running activity's remote is on screen, and each time that changes: while it
 * is, RemoteKeys.kt takes the phone's volume keys for it.
 */
export function followRemote(tell: (shown: boolean) => void): void {
  let told: boolean | undefined;
  const look = () => {
    const shown = keypad()?.checkVisibility() ?? false;
    if (shown !== told) tell((told = shown));
  };
  new MutationObserver(look).observe(document, {
    childList: true,
    subtree: true,
    // What can hide a tab that stays in the page.
    attributeFilter: ['class', 'hidden', 'style'],
  });
  look();
}

/** A volume key of the phone, which the webview keeps from the page: the keypad listens for it. */
export function pressVolumeKey(type: 'keydown' | 'keyup', key: string): void {
  keypad()?.dispatchEvent(new KeyboardEvent(type, { key, bubbles: true, cancelable: true }));
}

/** Calls `tick` as a finger goes down on a key of a remote (app/ui, RemoteKey.svelte). */
export function feelKeys(tick: () => void): void {
  const down = ({ target }: Event) => {
    if ((target as Element).closest('.remote-key:enabled')) tick();
  };
  document.addEventListener('pointerdown', down, { capture: true });
}
