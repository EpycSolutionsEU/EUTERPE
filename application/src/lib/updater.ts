/**
 * Tauri auto-updater bridge.
 *
 * The updater plugin (configured under `plugins.updater` in
 * `src-tauri/tauri.conf.json`) is the only supported way to ship desktop
 * updates. This module wraps it in a small, dependency-free hook: it checks
 * once on mount and exposes an explicit install action, so updating always
 * remains a user decision. A failed check is never fatal — the app keeps
 * working and only logs the failure.
 */

import { useCallback, useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateStatus =
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "ready"
  | "error";

export interface UpdaterState {
  status: UpdateStatus;
  /** Version of the pending update, or `null` when there is none. */
  version: string | null;
  /** Download and install the pending update, then relaunch the app. */
  install: () => Promise<void>;
}

/** Check for a published update once and expose an explicit install action. */
export function useUpdater(): UpdaterState {
  const [update, setUpdate] = useState<Update | null>(null);
  const [status, setStatus] = useState<UpdateStatus>("checking");

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const found = await check();
        if (cancelled) return;
        if (found) {
          setUpdate(found);
          setStatus("available");
        } else {
          setStatus("up-to-date");
        }
      } catch (err) {
        if (cancelled) return;
        console.warn("EUTERPE update check failed", err);
        setStatus("error");
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const install = useCallback(async () => {
    if (!update) return;
    try {
      setStatus("downloading");
      await update.downloadAndInstall();
      setStatus("ready");
      await relaunch();
    } catch (err) {
      console.warn("EUTERPE update install failed", err);
      setStatus("error");
    }
  }, [update]);

  return { status, version: update?.version ?? null, install };
}
