/**
 * React data-loading helpers. These keep the views thin: a view declares how to
 * load data and how often to refresh, and receives `{ data, error, loading }`.
 */

import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";

import { api, apiError, isTauriRuntime } from "./api";
import { channelKey } from "./format";
import type { ChannelId, MeterReading } from "./types";

export interface LoaderState<T> {
  data: T | null;
  error: string | null;
  loading: boolean;
  reload: () => void;
}

/**
 * Apply the persisted theme preference to the document root.
 *
 * Shared by the main window and the Windows tray popup: both are separate
 * webviews, so each has to put the `dark` class on its own `<html>`.
 */
export function useTheme(dark: boolean | null): void {
  useEffect(() => {
    if (dark == null) return;
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);
}

/**
 * Run an async loader on mount and, when `intervalMs` is set, on a timer.
 *
 * `load` is captured through a ref so callers can pass an inline closure
 * without re-triggering the effect on every render.
 */
export function useLoader<T>(load: () => Promise<T>, intervalMs?: number): LoaderState<T> {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const loadRef = useRef(load);
  loadRef.current = load;

  const run = useCallback(async (showLoading: boolean) => {
    if (showLoading) setLoading(true);
    try {
      const value = await loadRef.current();
      setData(value);
      setError(null);
    } catch (err) {
      setError(apiError(err));
    } finally {
      if (showLoading) setLoading(false);
    }
  }, []);

  useEffect(() => {
    void run(true);
    if (intervalMs && intervalMs > 0) {
      const handle = window.setInterval(() => void run(false), intervalMs);
      return () => window.clearInterval(handle);
    }
    return undefined;
  }, [run, intervalMs]);

  const reload = useCallback(() => void run(true), [run]);

  return { data, error, loading, reload };
}

/**
 * Wrap an imperative action so its failure is surfaced inline instead of being
 * swallowed. `run` resolves once the action has finished.
 */
export function useAction(onDone?: () => void): {
  error: string | null;
  clear: () => void;
  run: (fn: () => Promise<unknown>) => Promise<void>;
} {
  const [error, setError] = useState<string | null>(null);
  const doneRef = useRef(onDone);
  doneRef.current = onDone;

  const run = useCallback(async (fn: () => Promise<unknown>) => {
    try {
      await fn();
      setError(null);
      doneRef.current?.();
    } catch (err) {
      setError(apiError(err));
    }
  }, []);

  const clear = useCallback(() => setError(null), []);

  return { error, clear, run };
}

/**
 * Keep a locally editable copy of a value that is also refreshed from the
 * backend. Local edits win until the backend reports a different value.
 */
export function useMirrored<T>(
  external: T | null | undefined,
  fallback: T,
): [T, (next: T) => void] {
  const [value, setValue] = useState<T>(fallback);
  const lastLocal = useRef<T | null>(null);

  useEffect(() => {
    if (external == null) return;
    if (lastLocal.current !== null && Object.is(lastLocal.current, external)) {
      lastLocal.current = null;
      return;
    }
    if (lastLocal.current === null) setValue(external);
  }, [external]);

  const set = useCallback((next: T) => {
    lastLocal.current = next;
    setValue(next);
  }, []);

  return [value, set];
}

/**
 * Run `onChange` whenever the platform reports an audio configuration change:
 * a default-device switch, a device being added or removed, or the system
 * volume or mute being changed outside EUTERPE.
 *
 * Notifications arrive in bursts (dragging the system volume slider fires many
 * of them), so the handler is debounced into a single trailing call.
 */
export function useAudioChangeListener(onChange: () => void, delayMs = 250): void {
  const handler = useRef(onChange);
  handler.current = onChange;

  useEffect(() => {
    // Outside the Tauri shell there is no event bridge; subscribing would
    // reject with an unhandled promise error.
    if (!isTauriRuntime()) return undefined;
    let timer: number | undefined;
    let disposed = false;
    const pending = listen("euterpe://audio-changed", () => {
      if (timer !== undefined) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        if (!disposed) handler.current();
      }, delayMs);
    });
    return () => {
      disposed = true;
      if (timer !== undefined) window.clearTimeout(timer);
      void pending.then((unlisten) => unlisten());
    };
  }, [delayMs]);
}

/**
 * Poll a set of channel meters. Returns a map keyed by [`channelKey`], holding
 * a status-carrying [`MeterReading`] per source.
 *
 * Works for every mixer source the backend can meter: endpoints (capture), the
 * system mix and individual applications (Core Audio Process Taps). Each entry
 * carries the backend's own status, so a source that cannot be metered is shown
 * as "unsupported"/"unavailable"/… rather than as silence. The map is replaced
 * atomically on each tick so React re-renders once per tick.
 */
export function useMeterPoll(
  sources: ChannelId[],
  enabled: boolean,
  intervalMs = 600,
): Record<string, MeterReading> {
  const [readings, setReadings] = useState<Record<string, MeterReading>>({});
  const sourcesRef = useRef(sources);
  sourcesRef.current = sources;
  // Re-subscribe only when the set of sources actually changes, not on every
  // render (callers build the array inline).
  const signature = sources.map(channelKey).join("|");

  useEffect(() => {
    if (!enabled) {
      setReadings({});
      return undefined;
    }
    let cancelled = false;
    const tick = async () => {
      const current = sourcesRef.current;
      const entries = await Promise.all(
        current.map(async (source) => {
          const key = channelKey(source);
          try {
            const reading = await api.channelMeter(source);
            return [key, reading] as const;
          } catch {
            // A rejected command is a real failure, not silence.
            return [key, { status: "error", level: null } as MeterReading] as const;
          }
        }),
      );
      if (cancelled) return;
      const next: Record<string, MeterReading> = {};
      for (const [key, reading] of entries) {
        next[key] = reading;
      }
      setReadings(next);
    };
    void tick();
    const handle = window.setInterval(() => void tick(), intervalMs);
    return () => {
      cancelled = true;
      window.clearInterval(handle);
    };
  }, [enabled, intervalMs, signature]);

  return readings;
}
