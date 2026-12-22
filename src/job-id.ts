/** Tells this page from the one before a reload, whose last calls may still be on their way. */
export const page = crypto.getRandomValues(new Uint32Array(1))[0].toString(36);
let last = 0;

/** Names a request or a socket for the native side (src-tauri/src/hub/jobs.rs). */
export interface JobId {
  page: string;
  serial: number;
}

export function newJobId(): JobId {
  last += 1;
  return { page, serial: last };
}
