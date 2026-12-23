/**
 * General settings tab: device identity, language and application behaviour.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, EuterpeInput, EuterpeSelect, type SelectOption } from "../../ui";
import type { SettingsPatch } from "../../lib/types";
import { ToggleRow } from "./toggle-row";

export function GeneralTab({
  form,
  update,
}: {
  form: SettingsPatch;
  update: (patch: Partial<SettingsPatch>) => void;
}) {
  const { t, i18n } = useTranslation();

  const languageOptions: SelectOption[] = [
    { value: "system", label: t("settings.systemDefault") },
    { value: "en", label: "English" },
    { value: "de", label: "Deutsch" },
  ];

  return (
    <div className="space-y-4">
      <ContentSurface title={t("settings.identity")} description={t("settings.identityDesc")}>
        <div className="space-y-3">
          <div>
            <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="device-name">
              {t("settings.deviceName")}
            </label>
            <EuterpeInput
              id="device-name"
              value={form.deviceName ?? ""}
              onChange={(event) => update({ deviceName: event.target.value })}
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="language">
              {t("settings.language")}
            </label>
            <EuterpeSelect
              label={t("settings.language")}
              value={form.language ?? "system"}
              options={languageOptions}
              onChange={(next) => {
                update({ language: next });
                if (next === "en" || next === "de") void i18n.changeLanguage(next);
              }}
            />
          </div>
        </div>
      </ContentSurface>

      <ContentSurface title={t("settings.behaviour")} description={t("settings.behaviourDesc")} bodyClassName="p-0">
        <div className="divide-y divide-surface-line">
          <ToggleRow
            label={t("settings.darkTheme")}
            checked={form.darkTheme ?? true}
            onChange={(next) => {
              update({ darkTheme: next });
              document.documentElement.classList.toggle("dark", next);
            }}
          />
          <ToggleRow
            label={t("settings.launchAtLogin")}
            checked={form.launchAtStartup ?? false}
            onChange={(next) => update({ launchAtStartup: next })}
          />
          <ToggleRow
            label={t("settings.startMinimised")}
            checked={form.startMinimized ?? false}
            onChange={(next) => update({ startMinimized: next })}
          />
          <ToggleRow
            label={t("settings.minimiseToTray")}
            checked={form.minimizeToTray ?? true}
            onChange={(next) => update({ minimizeToTray: next })}
          />
          <ToggleRow
            label={t("settings.errorReporting")}
            hint={t("settings.errorReportingHint")}
            checked={form.errorReporting ?? false}
            onChange={(next) => update({ errorReporting: next })}
          />
        </div>
      </ContentSurface>
    </div>
  );
}
