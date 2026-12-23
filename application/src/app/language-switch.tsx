/**
 * Compact EN/DE language switch shown in the topbar.
 */

import { useTranslation } from "react-i18next";

import { LANGS } from "../lib/i18n";

export function LanguageSwitch() {
  const { t, i18n } = useTranslation();
  const lang = i18n.resolvedLanguage;
  return (
    <div
      className="no-drag flex items-center gap-0.5 rounded-md border border-surface-line bg-surface-overlay p-0.5"
      role="group"
      aria-label={t("app.language")}
    >
      {LANGS.map((entry) => (
        <button
          key={entry.code}
          type="button"
          onClick={() => void i18n.changeLanguage(entry.code)}
          aria-pressed={lang === entry.code}
          title={entry.label}
          className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase transition-colors ${
            lang === entry.code
              ? "bg-accent/20 text-accent"
              : "text-content-muted hover:text-content-secondary"
          }`}
        >
          {entry.code}
        </button>
      ))}
    </div>
  );
}
