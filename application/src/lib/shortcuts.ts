/**
 * Window-scoped keyboard shortcuts.
 *
 * Shortcuts run inside the focused webview instead of being registered as
 * OS-global hotkeys: a global registration would take the chord away from every
 * other application, while these bindings only apply while an EUTERPE window is
 * active. A binding is declared per platform because the conventional modifier
 * differs — Command on macOS, Alt on Windows and Linux.
 *
 * Every shortcut is described once in [`SHORTCUT_DEFINITIONS`]; a surface only
 * binds an id to its action. The binding a key press is matched against is
 * resolved at press time from the defaults plus whatever the user rebound in
 * the settings, so a change applies without re-registering the listener.
 *
 * The user's bindings live in the Tauri general-purpose store (the same
 * `settings.json` as the language preference), so they survive a restart.
 */

import { LazyStore } from "@tauri-apps/plugin-store";
import { useEffect, useRef, useSyncExternalStore } from "react";

import { isTauriRuntime } from "./api";

/** A modifier-plus-key combination, matching the DOM keyboard event fields. */
export interface Chord {
  /** `KeyboardEvent.key` in lower case, for example `"q"`. */
  key: string;
  /** Command on macOS; the Windows or Super key elsewhere. */
  meta?: boolean;
  alt?: boolean;
  ctrl?: boolean;
  shift?: boolean;
}

/** A shortcut the application offers, together with its default bindings. */
export interface ShortcutDefinition {
  /** Stable identifier, for example `"app.quit"`. */
  id: string;
  /** i18n key of the label shown in the settings editor. */
  labelKey: string;
  /** Default binding on macOS. */
  mac: Chord;
  /** Default binding on Windows and Linux. */
  other: Chord;
}

/** A shortcut bound to its action by a surface. */
export interface Shortcut {
  /** Identifier of one of [`SHORTCUT_DEFINITIONS`]. */
  id: string;
  /** Invoked on a match; the browser's default handling is prevented. */
  run: () => void;
}

/** Every shortcut the application offers, in the order the editor lists them. */
export const SHORTCUT_DEFINITIONS: ShortcutDefinition[] = [
  {
    id: "app.quit",
    labelKey: "settings.shortcuts.quit",
    mac: { key: "q", meta: true },
    other: { key: "q", alt: true },
  },
];

/** Key under which the user's bindings live in the store. */
const STORAGE_KEY = "euterpe.shortcuts";
/** File name of the general settings store, relative to the app data dir. */
const STORE_FILE = "settings.json";

// The handle is created eagerly but only touches the backend on first use, so
// importing this module outside the Tauri shell stays safe.
const store = new LazyStore(STORE_FILE, { autoSave: true });

/** Whether the webview runs on macOS. */
export function isMacPlatform(): boolean {
  if (typeof navigator === "undefined") return false;

  // `navigator.platform` is deprecated but is the only synchronous signal the
  // webview offers; the user agent is the fallback where it is unavailable.
  return /mac/i.test(navigator.platform || navigator.userAgent);
}

function findDefinition(id: string): ShortcutDefinition | undefined {
  return SHORTCUT_DEFINITIONS.find((entry) => entry.id === id);
}

/** Default chord of `id` on the current platform, or `null` when unknown. */
function defaultChord(id: string): Chord | null {
  const definition = findDefinition(id);
  if (!definition) return null;

  return isMacPlatform() ? definition.mac : definition.other;
}

// ---------------------------------------------------------------------------
// In-memory state
// ---------------------------------------------------------------------------

type Listener = () => void;

const listeners = new Set<Listener>();

/**
 * Bindings the user replaced, keyed by shortcut id. The chord applies to the
 * platform this device runs, which is the only one the editor can observe.
 */
let overrides: Record<string, Chord> = {};

function emit(): void {
  for (const listener of listeners) listener();
}

/** Subscribe to binding changes; used by the reactive hooks below. */
function subscribe(listener: Listener): () => void {
  listeners.add(listener);

  return () => {
    listeners.delete(listener);
  };
}

/** The chord a key press is matched against: the user's binding, else the default. */
function chordFor(id: string): Chord | null {
  return overrides[id] ?? defaultChord(id);
}

// ---------------------------------------------------------------------------
// Presentation and recording
// ---------------------------------------------------------------------------

/**
 * Render `id`'s current binding the way the platform writes it: macOS uses its
 * modifier glyphs without separators (`⌘Q`), Windows and Linux spell the
 * modifiers out and join them with `+` (`Alt+Q`).
 */
export function formatShortcut(id: string): string {
  const chord = chordFor(id);
  if (!chord) return "";

  const mac = isMacPlatform();
  const parts: string[] = [];

  if (chord.ctrl) parts.push(mac ? "⌃" : "Ctrl");
  if (chord.alt) parts.push(mac ? "⌥" : "Alt");
  if (chord.shift) parts.push(mac ? "⇧" : "Shift");
  if (chord.meta) parts.push(mac ? "⌘" : "Super");
  parts.push(chord.key.toUpperCase());

  return mac ? parts.join("") : parts.join("+");
}

/** True when `event` matches the chord exactly, absent modifiers included. */
function matches(chord: Chord, event: KeyboardEvent): boolean {
  return (
    event.key.toLowerCase() === chord.key &&
    event.metaKey === Boolean(chord.meta) &&
    event.altKey === Boolean(chord.alt) &&
    event.ctrlKey === Boolean(chord.ctrl) &&
    event.shiftKey === Boolean(chord.shift)
  );
}

/**
 * Translate a key press into a chord, or `null` while only a modifier is held —
 * there is no key to bind yet, so the caller keeps recording.
 */
export function chordFromEvent(event: KeyboardEvent): Chord | null {
  if (event.key === "Meta" || event.key === "Alt" || event.key === "Control" || event.key === "Shift" || event.key === "AltGraph") {
    return null;
  }

  return {
    key: event.key.toLowerCase(),
    meta: event.metaKey || undefined,
    alt: event.altKey || undefined,
    ctrl: event.ctrlKey || undefined,
    shift: event.shiftKey || undefined,
  };
}

// ---------------------------------------------------------------------------
// Rebindings
// ---------------------------------------------------------------------------

function isChord(value: unknown): value is Chord {
  if (!value || typeof value !== "object") return false;

  const chord = value as Record<string, unknown>;
  if (typeof chord.key !== "string" || chord.key.length === 0) return false;

  return [chord.meta, chord.alt, chord.ctrl, chord.shift].every(
    (modifier) => modifier === undefined || typeof modifier === "boolean",
  );
}

/** Keep only chords of known shortcuts; anything else is ignored on read. */
function parseOverrides(value: unknown): Record<string, Chord> {
  const result: Record<string, Chord> = {};
  if (!value || typeof value !== "object") return result;

  for (const [id, chord] of Object.entries(value as Record<string, unknown>)) {
    if (findDefinition(id) && isChord(chord)) result[id] = chord;
  }

  return result;
}

/** Persist the bindings; a failure is not allowed to break the UI. */
async function persistOverrides(): Promise<void> {
  if (!isTauriRuntime()) return;

  try {
    await store.set(STORAGE_KEY, overrides);
  } catch {
    // Persisting the bindings is best-effort.
  }
}

/** Replace the binding of `id` with the chord the user recorded. */
export function setShortcut(id: string, chord: Chord): void {
  if (!findDefinition(id)) return;

  overrides = { ...overrides, [id]: chord };
  emit();
  void persistOverrides();
}

/** Drop the user's binding of `id` so the default applies again. */
export function resetShortcut(id: string): void {
  if (!overrides[id]) return;

  const next = { ...overrides };
  delete next[id];
  overrides = next;
  emit();
  void persistOverrides();
}

// ---------------------------------------------------------------------------
// Loading
// ---------------------------------------------------------------------------

async function readOverrides(): Promise<void> {
  if (!isTauriRuntime()) return;

  try {
    overrides = parseOverrides(await store.get<unknown>(STORAGE_KEY));
    emit();
  } catch {
    // A missing or unreadable store leaves the defaults in place.
  }
}

async function watchOverrides(): Promise<void> {
  if (!isTauriRuntime()) return;

  try {
    // Another window may rebind while this one is open; mirroring the change
    // lets the running surface follow without a restart.
    await store.onChange<unknown>((key, value) => {
      if (key !== STORAGE_KEY) return;

      overrides = parseOverrides(value);
      emit();
    });
  } catch {
    // Watching is best-effort; only live updates are lost without it.
  }
}

void readOverrides();
void watchOverrides();

// ---------------------------------------------------------------------------
// React bindings
// ---------------------------------------------------------------------------

/** The formatted binding of `id`, re-rendered whenever the user rebinds it. */
export function useShortcutLabel(id: string): string {
  return useSyncExternalStore(subscribe, () => formatShortcut(id));
}

/** Whether `id` currently runs on a user binding instead of its default. */
export function useShortcutOverridden(id: string): boolean {
  return useSyncExternalStore(subscribe, () => Boolean(overrides[id]));
}

/**
 * Bind `shortcuts` for as long as the calling component is mounted.
 *
 * The list is read through a ref, so a surface can pass an inline array without
 * re-registering the listener on every render. The chord is resolved per press,
 * which is what makes a rebinding take effect immediately.
 */
export function useShortcuts(shortcuts: Shortcut[]): void {
  const list = useRef(shortcuts);
  list.current = shortcuts;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      for (const shortcut of list.current) {
        const chord = chordFor(shortcut.id);
        if (!chord || !matches(chord, event)) continue;

        event.preventDefault();
        shortcut.run();
        return;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
