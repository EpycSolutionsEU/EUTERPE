/**
 * Mixer tab: mixer display preferences.
 */

import { useTranslation } from "react-i18next";

import { SettingsGroup } from "../../ui";
import { applyUiMotion } from "../../lib/hooks";
import type { SettingsPatch } from "../../lib/types";
import { ToggleRow } from "./toggle-row";

export function MixerTab({
  form,
  update,
}: {
  form: SettingsPatch;
  update: (patch: Partial<SettingsPatch>) => void;
}) {
  const { t } = useTranslation();

  return (
    <SettingsGroup title={t("settings.mixer")} description={t("settings.mixerDesc")}>
      <ToggleRow
        label={t("settings.showHelpers")}
        hint={t("settings.showHelpersHint")}
        checked={form.showHelpers ?? false}
        onChange={(next) => update({ showHelpers: next })}
      />
      <ToggleRow
        label={t("settings.trayAnimations")}
        hint={t("settings.trayAnimationsHint")}
        checked={form.trayAnimations ?? true}
        onChange={(next) => {
          update({ trayAnimations: next });
          // Apply at once so the whole UI reacts without a reload, mirroring the
          // theme toggle.
          applyUiMotion(next);
        }}
      />
    </SettingsGroup>
  );
}
