/**
 * Shortcuts settings tab: rebinding of the application's keyboard shortcuts.
 *
 * A binding is recorded, not typed: while a row is armed the window swallows
 * every key press before any shortcut listener sees it, so the combination the
 * user presses is captured instead of triggering its action. The recorded chord
 * is stored through the Tauri general-purpose store and applies immediately.
 */

import { RotateCcw } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, EuterpeButton, EuterpeIconButton, SettingsRow } from "../../ui";
import {
  SHORTCUT_DEFINITIONS,
  chordFromEvent,
  resetShortcut,
  setShortcut,
  useShortcutLabel,
  useShortcutOverridden,
  type ShortcutDefinition,
} from "../../lib/shortcuts";

function ShortcutRow({ definition }: { definition: ShortcutDefinition }) {
  const { t } = useTranslation();
  const label = useShortcutLabel(definition.id);
  const overridden = useShortcutOverridden(definition.id);
  const [recording, setRecording] = useState(false);

  useEffect(() => {
    if (!recording) return undefined;

    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();

      if (event.key === "Escape") {
        setRecording(false);
        return;
      }

      const chord = chordFromEvent(event);
      // A bare key would swallow ordinary typing in every text field, so a
      // binding has to keep at least one of the chord modifiers.
      if (!chord || !(chord.meta || chord.alt || chord.ctrl)) return;

      setShortcut(definition.id, chord);
      setRecording(false);
    };

    // Capture phase on the window runs before the shortcut listener below it.
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, definition.id]);

  return (
    <SettingsRow label={t(definition.labelKey)}>
      <kbd
        className="rounded-md border border-surface-line bg-surface-overlay px-2 py-1 font-mono text-[11px] font-semibold text-content-secondary"
        aria-live="polite"
      >
        {recording ? t("settings.shortcuts.recording") : label}
      </kbd>

      <EuterpeButton size="sm" variant="secondary" onClick={() => setRecording((value) => !value)}>
        {recording ? t("settings.shortcuts.cancel") : t("settings.shortcuts.record")}
      </EuterpeButton>

      <EuterpeIconButton
        size="sm"
        variant="ghost"
        label={t("settings.shortcuts.reset")}
        disabled={!overridden}
        onClick={() => resetShortcut(definition.id)}
      >
        <RotateCcw size={14} />
      </EuterpeIconButton>
    </SettingsRow>
  );
}

export function ShortcutsTab() {
  const { t } = useTranslation();

  return (
    <div className="space-y-4">
      <ContentSurface
        title={t("settings.shortcuts.title")}
        description={t("settings.shortcuts.desc")}
        bodyClassName="p-0"
      >
        <div className="divide-y divide-surface-line">
          {SHORTCUT_DEFINITIONS.map((definition) => (
            <ShortcutRow key={definition.id} definition={definition} />
          ))}
        </div>
      </ContentSurface>
    </div>
  );
}
