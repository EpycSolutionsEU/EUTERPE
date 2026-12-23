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
 * Write the motion preference to the document root.
 *
 * Kept separate so the settings toggle can apply a change at once, the same way
 * the theme toggle flips the `dark` class without waiting for a reload.
 */
export function applyUiMotion(enabled: boolean): void {
  document.documentElement.dataset.motion = enabled ? "on" : "off";
}

/**
 * Apply the persisted UI-motion preference to the document root.
 *
 * The one switch that used to cover only the tray now covers every animated
 * surface: the `data-motion` attribute lets `styles.css` neutralise all
 * transitions and animations at once, and components with a scripted animation
 * (the volume slider) read it before running. The value is unknown until the
 * config has loaded, and motion is on by default, so `null` means on.
 */
export function useUiMotion(enabled: boolean | null): void {
  useEffect(() => {
    applyUiMotion(enabled ?? true);
  }, [enabled]);
}

/**
 * Run an async loader on mount and, when `intervalMs` is set, on a timer.
 *
 * `load` is captured through a ref so callers can pass an inline closure
 * without re-triggering the effect on every render.
 *
 * Requests are independent and can resolve out of order: the timer tick and a
 * `reload()` (for example the one the audio-change listener triggers when a mute
 * rebuilds the Core Audio graph) can run at the same time, and the slow one may
 * finish last. Only the response of the newest request is applied, so a stale
 * reply can never roll the loaded value back to an older state.
 */
export function useLoader<T>(load: () => Promise<T>, intervalMs?: number): LoaderState<T> {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const loadRef = useRef(load);
  loadRef.current = load;

  // Id of the newest request. A completion whose id is no longer current is
  // discarded rather than written, so the value only ever moves forward.
  const latest = useRef(0);

  const run = useCallback(async (showLoading: boolean) => {
    const request = ++latest.current;
    if (showLoading) setLoading(true);
    try {
      const value = await loadRef.current();
      if (latest.current !== request) return;
      setData(value);
      setError(null);
    } catch (err) {
      if (latest.current !== request) return;
      setError(apiError(err));
    } finally {
      if (latest.current === request) setLoading(false);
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
    if (lastLocal.current !== null && sameValue(lastLocal.current, external)) {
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
 * Numbers the backend reports drift from what was written: audio endpoints
 * carry their volume as a 32-bit float, so a written `0.37` can come back as
 * `0.3700000047…`. Exact equality would then never hold and the mirror would
 * stop following the backend for good, so numbers are compared with a tolerance
 * that stays well below the smallest step a fader can produce.
 */
const MIRRORED_NUMBER_TOLERANCE = 1e-4;

function sameValue<T>(a: T, b: T): boolean {
  if (typeof a === "number" && typeof b === "number") {
    return Math.abs(a - b) < MIRRORED_NUMBER_TOLERANCE;
  }
  return Object.is(a, b);
}

/**
 * Throttle a callback to at most one call per `delayMs`, keeping the newest
 * arguments for one trailing call.
 *
 * Continuous inputs such as a volume fader report every step; without a
 * throttle each of those steps becomes its own backend write, which floods the
 * command queue and makes the whole surface stutter. The leading call keeps the
 * control feeling live while the trailing call guarantees the final value is
 * written.
 */
export function useThrottledCallback<Args extends unknown[]>(
  callback: (...args: Args) => void,
  delayMs = 120,
): (...args: Args) => void {
  const handler = useRef(callback);
  handler.current = callback;

  const lastCall = useRef(0);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<Args | null>(null);

  useEffect(
    () => () => {
      if (timer.current !== undefined) window.clearTimeout(timer.current);
    },
    [],
  );

  return useCallback(
    (...args: Args) => {
      const elapsed = Date.now() - lastCall.current;
      lastCall.current = Date.now();

      if (elapsed >= delayMs) {
        pending.current = null;
        handler.current(...args);
        return;
      }

      pending.current = args;
      if (timer.current === undefined) {
        timer.current = window.setTimeout(() => {
          timer.current = undefined;
          const latest = pending.current;
          pending.current = null;
          if (latest) {
            lastCall.current = Date.now();
            handler.current(...latest);
          }
        }, delayMs - elapsed);
      }
    },
    [delayMs],
  );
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
 *
 * Every source of a tick is fetched in a single backend call. That is what lets
 * the interval be short: resolving a source can be the expensive part, and the
 * backend then does the shared work once per tick instead of once per source.
 */
export function useMeterPoll(
  sources: ChannelId[],
  enabled: boolean,
  intervalMs = 100,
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
      if (current.length === 0) {
        setReadings({});
        return;
      }
      const next: Record<string, MeterReading> = {};
      try {
        const values = await api.channelMeters(current);
        current.forEach((source, index) => {
          // A missing reading is a real failure, not silence.
          next[channelKey(source)] = values[index] ?? METER_ERROR;
        });
      } catch {
        // A rejected command is a real failure, not silence.
        for (const source of current) {
          next[channelKey(source)] = METER_ERROR;
        }
      }
      if (cancelled) return;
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

/** Reading shown when a meter could not be fetched at all. */
const METER_ERROR: MeterReading = { status: "error", level: null };
