/**
 * Tauri auto-updater bridge.
 *
 * The updater plugin (configured under `plugins.updater` in
 * `src-tauri/tauri.conf.json`) is the only supported way to ship desktop
 * updates. This module wraps it in a small, dependency-free hook: it checks
 * once on mount and, in a packaged release build, downloads and installs the
 * update automatically before relaunching the app.
 *
 * A development build never auto-installs. A published release must not
 * overwrite the build a developer is working in, so there the update stays a
 * manual decision (`install`) surfaced by the topbar button. A failed check or
 * install is never fatal - it is logged and the app keeps working.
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

/**
 * Download and install an update, then relaunch into the new version.
 *
 * Shared by the automatic flow and the explicit install action so both behave
 * identically. A failure is logged and surfaced as `error`; the update stays
 * available so the caller can retry through `install`.
 */
async function installUpdate(
  update: Update,
  setStatus: (status: UpdateStatus) => void,
): Promise<void> {
  try {
    setStatus("downloading");
    await update.downloadAndInstall();
    setStatus("ready");
    await relaunch();
  } catch (err) {
    console.warn("EUTERPE update install failed", err);
    setStatus("error");
  }
}

/** Check for a published update and install it automatically in release builds. */
export function useUpdater(): UpdaterState {
  const [update, setUpdate] = useState<Update | null>(null);
  const [status, setStatus] = useState<UpdateStatus>("checking");

  useEffect(() => {
    let cancelled = false;
    const setIfActive = (next: UpdateStatus) => {
      if (!cancelled) setStatus(next);
    };

    void (async () => {
      try {
        const found = await check();
        if (cancelled) return;
        if (!found) {
          setStatus("up-to-date");
          return;
        }
        setUpdate(found);
        setStatus("available");
        // Auto-install only in a packaged release build. `import.meta.env.DEV`
        // is substituted at build time, so a `tauri dev` session keeps the
        // manual action while a `tauri build` installs unattended.
        if (!import.meta.env.DEV) {
          await installUpdate(found, setIfActive);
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
    await installUpdate(update, setStatus);
  }, [update]);

  return { status, version: update?.version ?? null, install };
}
