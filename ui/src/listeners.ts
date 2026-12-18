// Whether the SMTP listener and the MCP endpoint are listening, from the shell
// (crates/sendbox-app/src/listeners.rs).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useShellValue } from "./live";

/** Mirrors `Status` in the shell. */
export type ListenerStatus =
  /** Listening on `port`. */
  | { state: "running"; port: number }
  /** Not listening: another program holds `port`. */
  | { state: "portInUse"; port: number };

/** Mirrors `Listeners` in the shell. */
export interface Listeners {
  smtp: ListenerStatus;
  mcp: ListenerStatus;
}

/** Rejects with the reason if the core is not running. */
export function getListeners(): Promise<Listeners> {
  return invoke("listeners");
}

/** Calls `handler` whenever a listener's status changes, until the returned function is called. */
export function onListenersChanged(handler: (listeners: Listeners) => void): Promise<UnlistenFn> {
  return listen<Listeners>("listeners-changed", (event) => handler(event.payload));
}

/** The listeners' status, kept up to date; null until known, or while the core is not running. */
export function useListeners(): Listeners | null {
  return useShellValue(getListeners, onListenersChanged);
}
