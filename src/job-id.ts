/** Tells this page from the one before a reload, whose last calls may still be on their way. */
const page = crypto.getRandomValues(new Uint32Array(1))[0].toString(36);
let last = 0;

/** The id of a request or socket on the native side (src-tauri/src/hub/jobs.rs). */
export function newJobId(): string {
  last += 1;
  return `${page}-${last}`;
}
