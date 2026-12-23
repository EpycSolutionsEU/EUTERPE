/**
 * Application-wide i18n.
 *
 * Translations are provided by `react-i18next`/`i18next`; this module only
 * wires the dictionaries in `en.ts`/`de.ts` into the library and exposes the
 * few application-specific pieces (language list, detection, locale helper).
 *
 * The dictionaries are flat maps whose keys contain dots, so both key and
 * namespace separators are disabled and i18next resolves every key literally.
 * Placeholders use single braces (`{name}`) and interpolation is not
 * HTML-escaped, because React escapes the rendered text nodes itself.
 *
 * The chosen language is persisted in the Tauri general-purpose store (the
 * `settings.json` file inside the application data directory) and is also
 * driven by the backend `language` setting ("system" | "en" | "de").
 */

import { LazyStore } from "@tauri-apps/plugin-store";
import i18n from "i18next";
import { initReactI18next, useTranslation } from "react-i18next";

import { isTauriRuntime } from "../api";
import { de } from "./de";
import { en } from "./en";

export type Lang = "en" | "de";

/** Selectable languages for the switcher, in display order. */
export const LANGS: Array<{ code: Lang; label: string }> = [
  { code: "en", label: "English" },
  { code: "de", label: "Deutsch" },
];

/** Key under which the language preference lives in the store. */
const STORAGE_KEY = "euterpe.lang";
/** File name of the general settings store, relative to the app data dir. */
const STORE_FILE = "settings.json";

// The handle is created eagerly but only touches the backend on first use, so
// importing this module outside the Tauri shell stays safe.
const store = new LazyStore(STORE_FILE, { autoSave: true });

/** Pick a language from the OS/browser preference. */
export function detectLang(): Lang {
  if (typeof navigator !== "undefined" && navigator.language.toLowerCase().startsWith("de")) {
    return "de";
  }

  return "en";
}

function isLang(value: unknown): value is Lang {
  return value === "en" || value === "de";
}

/** Read the persisted language, or `null` when none is stored yet. */
async function readStoredLang(): Promise<Lang | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  try {
    const stored = await store.get<unknown>(STORAGE_KEY);
    return isLang(stored) ? stored : null;
  } catch {
    return null;
  }
}

/** Persist the language preference; a failure is not allowed to break the UI. */
async function persistLang(lang: Lang): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }

  try {
    await store.set(STORAGE_KEY, lang);
  } catch {
    // Persisting the preference is best-effort.
  }
}

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, de: { translation: de } },
  lng: detectLang(),
  fallbackLng: "en",
  supportedLngs: ["en", "de"],
  defaultNS: "translation",
  // Keep the dotted dictionary keys intact instead of splitting them into
  // nested paths.
  keySeparator: false,
  nsSeparator: false,
  interpolation: {
    // React escapes text nodes itself; escaping here would double-encode.
    escapeValue: false,
    // The dictionaries use single braces for placeholders.
    prefix: "{",
    suffix: "}",
  },
  returnNull: false,
  react: { useSuspense: false },
});

// Persist the choice and reflect it on <html> so assistive tech and styling can
// react, no matter whether the change came from the switcher or the backend.
i18n.on("languageChanged", (lang) => {
  if (isLang(lang)) {
    void persistLang(lang);
  }

  if (typeof document !== "undefined") {
    document.documentElement.lang = lang;
  }
});

// The store is asynchronous while i18next initialises synchronously, so the
// persisted preference is applied right after the first render.
void readStoredLang().then((stored) => {
  if (stored && stored !== i18n.resolvedLanguage) {
    void i18n.changeLanguage(stored);
  }
});

// Apply the initial language to <html> as well.
if (typeof document !== "undefined") {
  document.documentElement.lang = i18n.resolvedLanguage ?? detectLang();
}

/**
 * The active application language, narrowed to the two supported values.
 *
 * `react-i18next` exposes the language as a plain string, while the formatting
 * helpers in `lib/format.ts` expect the `Lang` union.
 */
export function useLang(): Lang {
  const { i18n: instance } = useTranslation();
  return instance.resolvedLanguage === "de" ? "de" : "en";
}
