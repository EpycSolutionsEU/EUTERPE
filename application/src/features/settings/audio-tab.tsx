/**
 * Audio tab: input-device preference and the read-only backend capability grid.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeSelect, StatusBadge, type SelectOption } from "../../ui";
import type { AudioSnapshot, Capabilities, SettingsPatch } from "../../lib/types";
import type { LoaderState } from "../../lib/hooks";

/** Backend capability flags shown as a read-only support grid on the Audio tab. */
const CAPABILITY_KEYS: Array<keyof Capabilities> = [
  "master_volume",
  "device_volume",
  "device_mute",
  "default_device_switch",
  "wireless_connect",
  "process_enumeration",
  "per_process_volume",
  "per_process_mute",
  "input_metering",
  "output_metering",
];

export function AudioTab({
  form,
  update,
  capabilities,
  snapshot,
}: {
  form: SettingsPatch;
  update: (patch: Partial<SettingsPatch>) => void;
  capabilities: LoaderState<Capabilities>;
  snapshot: LoaderState<AudioSnapshot>;
}) {
  const { t } = useTranslation();

  const caps = capabilities.data;

  // Input devices offered for a deliberate manual choice. The system default
  // input is always listed but EUTERPE never switches the macOS default itself.
  const inputDevices = (snapshot.data?.devices ?? []).filter((d) => d.direction === "input");
  const systemInput = inputDevices.find((d) => d.is_default) ?? null;
  const selectedInput = form.preferredInputDevice ?? "";
  const selectedInputDevice = inputDevices.find((d) => d.id === selectedInput) ?? null;
  const selectedInputMissing = selectedInput !== "" && !selectedInputDevice;
  const inputOptions: SelectOption[] = [
    {
      value: "",
      label: systemInput
        ? `${t("settings.inputFollowSystem")} — ${systemInput.name}`
        : t("settings.inputFollowSystem"),
    },
    ...inputDevices.map((device) => ({
      value: device.id,
      label: device.name,
      description: device.is_default ? t("settings.systemDefault") : undefined,
    })),
  ];

  return (
    <div className="space-y-4">
      {capabilities.error && <ErrorNote message={capabilities.error} />}
      {snapshot.error && <ErrorNote message={snapshot.error} />}
      <ContentSurface title={t("settings.inputDevice")} description={t("settings.inputDeviceDesc")}>
        <div className="space-y-3">
          <span className="block text-xs font-medium text-content-secondary">
            {t("settings.inputDevice")}
          </span>
          <EuterpeSelect
            label={t("settings.inputDevice")}
            value={selectedInput}
            options={inputOptions}
            onChange={(next) => {
              const device = inputDevices.find((d) => d.id === next) ?? null;
              update({ preferredInputDevice: next, preferredInputName: device?.name ?? "" });
            }}
          />
          {inputDevices.length === 0 ? (
            <p className="text-xs text-content-muted">{t("settings.inputNone")}</p>
          ) : selectedInputMissing ? (
            <ErrorNote
              message={`${t("settings.inputUnavailable")}. ${t("settings.inputUnavailableHint")}`}
            />
          ) : (
            <p className="text-xs text-content-muted">
              {t("settings.inputCurrent", {
                name: (selectedInputDevice ?? systemInput)?.name ?? t("common.na"),
              })}
            </p>
          )}
        </div>
      </ContentSurface>
      <ContentSurface
        title={t("settings.audioCapabilities")}
        description={t("settings.audioCapabilitiesDesc")}
      >
        {caps ? (
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {CAPABILITY_KEYS.map((key) => {
              const supported = caps[key] === true;
              return (
                <div
                  key={String(key)}
                  className="flex items-center justify-between gap-3 rounded-md border border-surface-line bg-surface-overlay px-3 py-2"
                >
                  <span className="text-xs text-content-secondary">{t(`cap.${String(key)}`)}</span>
                  <StatusBadge tone={supported ? "good" : "neutral"}>
                    {supported ? t("diagnostics.supported") : t("diagnostics.unavailable")}
                  </StatusBadge>
                </div>
              );
            })}
          </div>
        ) : (
          <p className="text-xs text-content-muted">{t("common.loading")}</p>
        )}
      </ContentSurface>
    </div>
  );
}
