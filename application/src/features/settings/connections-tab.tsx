/**
 * Connections tab: control and audio port configuration.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, EuterpeInput } from "../../ui";
import type { SettingsPatch } from "../../lib/types";

export function ConnectionsTab({
  form,
  update,
}: {
  form: SettingsPatch;
  update: (patch: Partial<SettingsPatch>) => void;
}) {
  const { t } = useTranslation();

  return (
    <ContentSurface title={t("settings.network")} description={t("settings.networkDesc")}>
      <div className="grid grid-cols-2 gap-3">
        <div>
          <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="control-port">
            {t("settings.controlPort")}
          </label>
          <EuterpeInput
            id="control-port"
            type="number"
            min={1}
            max={65535}
            className="font-mono"
            value={form.controlPort ?? 0}
            onChange={(event) => update({ controlPort: Number(event.target.value) })}
          />
        </div>
        <div>
          <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="audio-port">
            {t("settings.audioPort")}
          </label>
          <EuterpeInput
            id="audio-port"
            type="number"
            min={1}
            max={65535}
            className="font-mono"
            value={form.audioPort ?? 0}
            onChange={(event) => update({ audioPort: Number(event.target.value) })}
          />
        </div>
      </div>
      <p className="mt-3 text-[11px] text-content-muted">{t("settings.portHint")}</p>
    </ContentSurface>
  );
}
