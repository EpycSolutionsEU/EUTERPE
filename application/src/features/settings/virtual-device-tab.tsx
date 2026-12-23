/**
 * Virtual device tab: real driver status, requirements and install/remove
 * actions for the optional EUTERPE virtual audio device.
 */

import { Download, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, EuterpeSelect, StatusBadge, type SelectOption, type StatusTone } from "../../ui";
import { api } from "../../lib/api";
import type { LoaderState } from "../../lib/hooks";
import type { InstallTarget, VirtualDeviceStatus, VirtualDeviceWireState } from "../../lib/types";

/** Honest per-state label and tone for the virtual-device section. */
const VIRTUAL_STATE_LABEL: Record<VirtualDeviceWireState, string> = {
  not_installed: "settings.virtual.notInstalled",
  install_available: "settings.virtual.installAvailable",
  installing: "settings.virtual.installing",
  installed_available: "settings.virtual.installedAvailable",
  installed_disabled: "settings.virtual.installedDisabled",
  error: "settings.virtual.error",
};

const VIRTUAL_STATE_TONE: Record<VirtualDeviceWireState, StatusTone> = {
  not_installed: "neutral",
  install_available: "accent",
  installing: "accent",
  installed_available: "good",
  installed_disabled: "warn",
  error: "bad",
};

export function VirtualDeviceTab({
  virtualDevice,
  driverAction,
  driverBusy,
  runDriver,
  installTarget,
  setInstallTarget,
}: {
  virtualDevice: LoaderState<VirtualDeviceStatus>;
  driverAction: { error: string | null; run: (fn: () => Promise<unknown>) => Promise<void> };
  driverBusy: boolean;
  runDriver: (fn: () => Promise<unknown>) => void;
  installTarget: InstallTarget;
  setInstallTarget: (next: InstallTarget) => void;
}) {
  const { t } = useTranslation();

  // Virtual device: real driver status plus the scopes this platform supports.
  const vd = virtualDevice.data;
  const scopeOptions: SelectOption[] = (vd?.supported_targets ?? []).map((value) => ({
    value,
    label:
      value === "user" ? t("settings.virtual.scopeUser") : t("settings.virtual.scopeSystem"),
  }));
  const driverInstalled =
    vd?.state === "installed_available" || vd?.state === "installed_disabled";

  return (
    <div className="space-y-4">
      {virtualDevice.error && <ErrorNote message={virtualDevice.error} />}
      {driverAction.error && <ErrorNote message={driverAction.error} />}
      <ContentSurface title={t("settings.virtual.title")} description={t("settings.virtual.desc")}>
        {vd ? (
          <div className="space-y-4">
            <div className="flex items-center justify-between gap-3">
              <span className="text-xs text-content-secondary">{t("settings.virtual.state")}</span>
              <StatusBadge tone={VIRTUAL_STATE_TONE[vd.state]} dot>
                {t(VIRTUAL_STATE_LABEL[vd.state])}
              </StatusBadge>
            </div>
            <p className="text-xs text-content-muted">{vd.detail}</p>
            {vd.device_ids.length > 0 && (
              <div className="space-y-1">
                <span className="text-xs font-medium text-content-secondary">
                  {t("settings.virtual.devices")}
                </span>
                <ul className="space-y-1">
                  {vd.device_ids.map((id) => (
                    <li key={id} className="font-mono text-[11px] text-content-muted">
                      {id}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        ) : (
          <p className="text-xs text-content-muted">{t("common.loading")}</p>
        )}
      </ContentSurface>

      <ContentSurface title={t("settings.virtual.requirements")}>
        <div className="space-y-3">
          <p className="text-xs text-content-muted">{t("settings.virtual.reqDetail")}</p>
          <p className="text-xs text-content-muted">{t("settings.virtual.managed")}</p>

          {vd?.install_supported ? (
            driverInstalled ? (
              <div className="space-y-3">
                <p className="text-xs text-content-muted">{t("settings.virtual.downloadInfo")}</p>
                <EuterpeButton
                  variant="destructive"
                  icon={<Trash2 size={14} />}
                  disabled={driverBusy}
                  onClick={() => runDriver(() => api.uninstallVirtualDevice())}
                >
                  {t("settings.virtual.remove")}
                </EuterpeButton>
              </div>
            ) : (
              <div className="space-y-3">
                <div>
                  <span className="mb-1 block text-xs font-medium text-content-secondary">
                    {t("settings.virtual.scope")}
                  </span>
                  {scopeOptions.length > 1 ? (
                    <EuterpeSelect
                      label={t("settings.virtual.scope")}
                      value={installTarget}
                      options={scopeOptions}
                      onChange={(next) => setInstallTarget(next as InstallTarget)}
                    />
                  ) : (
                    <div className="space-y-1">
                      <StatusBadge tone="neutral">
                        {scopeOptions[0]?.label ?? t("settings.virtual.scopeSystem")}
                      </StatusBadge>
                      <p className="text-[11px] text-content-muted">
                        {t("settings.virtual.scopeFixed")}
                      </p>
                    </div>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <EuterpeButton
                    variant="secondary"
                    icon={<Download size={14} />}
                    disabled={driverBusy}
                    onClick={() => runDriver(() => api.downloadVirtualDevice())}
                  >
                    {t("settings.virtual.download")}
                  </EuterpeButton>
                  <EuterpeButton
                    variant="primary"
                    disabled={driverBusy}
                    onClick={() => runDriver(() => api.installVirtualDevice(installTarget))}
                  >
                    {t("settings.virtual.install")}
                  </EuterpeButton>
                </div>
                <p className="text-xs text-content-muted">{t("settings.virtual.installInfo")}</p>
              </div>
            )
          ) : (
            <p className="text-xs text-content-muted">{t("settings.virtual.notBundled")}</p>
          )}
        </div>
      </ContentSurface>
    </div>
  );
}
