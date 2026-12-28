import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { ApiFailure } from '../api/http';
import type { Failure } from './form';

/**
 * Loading, writing and focus for a panel of editable items. `fetchAll` must keep its identity
 * between renders: a new one loads again.
 */
export function usePanel<Data>(
  fetchAll: (signal?: AbortSignal) => Promise<Data>,
  messageFor: (status: number, at: string, code: string) => string,
) {
  const [data, setData] = useState<Data | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [error, setError] = useState<Failure>(null);
  const [pending, setPending] = useState(false);
  const prefix = useId();
  // Where focus goes once the next render shows it.
  const focusNext = useRef<(() => HTMLElement | null) | null>(null);
  // Only the newest load counts: an older one can answer later.
  const newest = useRef(0);
  const byId = (name: string) => document.getElementById(`${prefix}-${name}`);

  const load = useCallback(
    async (signal?: AbortSignal) => {
      const turn = ++newest.current;
      const outdated = () => signal?.aborted || turn !== newest.current;
      try {
        const loaded = await fetchAll(signal);
        if (outdated()) return;
        setData(loaded);
        setLoadFailed(false);
      } catch {
        if (!outdated()) setLoadFailed(true);
      }
    },
    [fetchAll],
  );

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  useEffect(() => {
    const target = focusNext.current;
    if (pending || !target) return;
    focusNext.current = null;
    // Never taken from somewhere the user has moved to. Some browsers leave it on a disabled button.
    const active = document.activeElement;
    if (active === document.body || active?.matches(':disabled'))
      target()?.focus();
  });

  function focusAfter(target: () => HTMLElement | null) {
    focusNext.current = target;
  }

  /** `heading` names where focus goes once loaded. */
  async function retry(heading: string) {
    setPending(true);
    setLoadFailed(false);
    await load();
    // The new Retry button if it failed again.
    focusAfter(() => byId('retry') ?? byId(heading));
    setPending(false);
  }

  /**
   * Returns the message of a failure, also when the panel is gone by then. `fallback` names where
   * focus goes if the pressed button is gone or disabled afterwards.
   */
  async function write(
    at: string,
    action: () => Promise<void>,
    done: () => void,
    ...fallback: string[]
  ) {
    const active = document.activeElement;
    let message: string | null = null;
    const pressed = active instanceof HTMLButtonElement ? active : null;
    setPending(true);
    setError(null);
    try {
      await action();
      await load();
      done();
    } catch (failure) {
      const { status, code } =
        failure instanceof ApiFailure ? failure : { status: -1, code: '' };
      message = messageFor(status, at, code);
      setError({ at, message });
      if (status === 409 || status === 404) await load();
    }
    focusAfter(() =>
      pressed?.isConnected && !pressed.disabled
        ? pressed
        : (fallback.map(byId).find((found) => found !== null) ?? null),
    );
    setPending(false);
    return message;
  }

  return {
    data,
    loadFailed,
    error,
    clearError: () => setError(null),
    pending,
    prefix,
    byId,
    focusAfter,
    reload: load,
    write,
    retry,
  };
}
