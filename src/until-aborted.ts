/** `work`, or the signal's reason as soon as it is aborted, after `onAbort`. */
export async function untilAborted<T>(
  work: Promise<T>,
  signal: AbortSignal | null | undefined,
  onAbort?: () => void,
): Promise<T> {
  if (!signal) return work;
  signal.throwIfAborted();
  let abort: () => void;
  const aborted = new Promise<never>((_, reject) => {
    abort = () => {
      onAbort?.();
      reject(signal.reason);
    };
    signal.addEventListener('abort', abort, { once: true });
  });
  try {
    return await Promise.race([work, aborted]);
  } finally {
    signal.removeEventListener('abort', abort!);
  }
}
