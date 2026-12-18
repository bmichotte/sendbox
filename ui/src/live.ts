// What the windows share to show what the shell says: something loaded from it, and listening to
// its events.

import type { UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

/** Something loaded from the shell: on its way, there, or the reason it could not be. */
export type Loaded<T> =
  | { status: "loading" }
  | { status: "ready"; value: T }
  | { status: "failed"; reason: string };

/** Stops `listening` once it has started; if it never did, there is nothing to stop. */
export function stopListening(listening: Promise<UnlistenFn>): void {
  listening.then(
    (stop) => stop(),
    () => {},
  );
}

/**
 * What `get` answers, then each new value `onChanged` hears; null until known, or `ifUnknown` if
 * the shell cannot say.
 */
export function useShellValue<T>(
  get: () => Promise<T>,
  onChanged: (handler: (value: T) => void) => Promise<UnlistenFn>,
  ifUnknown: T | null = null,
): T | null {
  const [value, setValue] = useState<T | null>(null);

  // `get` and `onChanged` name what the shell gives: they never change.
  useEffect(() => {
    let active = true;
    let changes = 0;
    const listening = onChanged((next) => {
      changes++;
      if (active) setValue(next);
    });
    // Asked once listening, so that no change slips in between; a change heard while asking is
    // newer than the answer.
    listening.then(() => {
      const heard = changes;
      const settle = (current: T | null) => {
        if (active && changes === heard) setValue(current);
      };
      return get().then(settle, () => settle(ifUnknown));
    }, () => active && setValue(ifUnknown));
    return () => {
      active = false;
      stopListening(listening);
    };
  }, []);

  return value;
}
