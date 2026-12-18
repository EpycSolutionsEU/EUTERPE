/**
 * Settings: persistent application configuration, grouped into tabs so related
 * options stay discoverable. Editable values are collected into a partial patch
 * and applied together with "Save". Read-only panels render live backend data
 * only: no account, subscription or invoice value is fabricated here.
 *
 * The whole view is built from the EUTERPE component system: form controls,
 * settings scaffolding and status feedback all come from `components/euterpe`,
 * so this screen no longer styles any control on its own.
 */

import { Check, Download, RotateCcw, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";

import {
  ContentSurface,
  EuterpeButton,
  EuterpeInput,
  EuterpeSelect,
  EuterpeSwitch,
  ErrorNote,
  SettingsGroup,
  SettingsRow,
  StatTile,
  StatusBadge,
  type SelectOption,
  type StatusTone,
} from "../components/euterpe";
import { api } from "../lib/api";
import { useAction, useLoader } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type { Capabilities, InstallTarget, SettingsPatch, VirtualDeviceWireState } from "../lib/types";
import AccountSettings from "./AccountSettings";
import SubscriptionSettings from "./SubscriptionSettings";

/** A single toggle row inside a `SettingsGroup`. */
function ToggleRow({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <SettingsRow label={label} hint={hint}>
      <EuterpeSwitch label={label} checked={checked} onChange={onChange} />
    </SettingsRow>
  );
}

type TabId =
  | "general"
  | "audio"
  | "virtual"
  | "mixer"
  | "connections"
  | "account"
  | "subscription"
  | "advanced";

const TABS: Array<{ id: TabId; labelKey: string }> = [
  { id: "general", labelKey: "settings.tabs.general" },
  { id: "audio", labelKey: "settings.tabs.audio" },
  { id: "virtual", labelKey: "settings.tabs.virtual" },
  { id: "mixer", labelKey: "settings.tabs.mixer" },
  { id: "connections", labelKey: "settings.tabs.connections" },
  { id: "account", labelKey: "settings.tabs.account" },
  { id: "subscription", labelKey: "settings.tabs.subscription" },
  { id: "advanced", labelKey: "settings.tabs.advanced" },
];

/** Tabs that actually edit the configuration, so "Save" is shown for them only. */
const EDITABLE_TABS = new Set<TabId>(["general", "audio", "mixer", "connections"]);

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

/** Backend capability flags shown as a read-only support grid on the Audio tab. */
const CAPABILITY_KEYS: Array<keyof Capabilities> = [
  "master_volume",
  "device_volume",
  "device_mute",
  "default_device_switch",
  "process_enumeration",
  "per_process_volume",
  "per_process_mute",
  "input_metering",
  "output_metering",
];

export default function SettingsSection() {
  const { t, setLang } = useI18n();
  const config = useLoader(api.config);
  const info = useLoader(api.appInfo);
  const capabilities = useLoader(api.capabilities);
  const snapshot = useLoader(api.snapshot);
  const virtualDevice = useLoader(api.virtualDevice);
  const action = useAction(config.reload);
  const [form, setForm] = useState<SettingsPatch>({});
  const [tab, setTab] = useState<TabId>("general");
  const [installTarget, setInstallTarget] = useState<InstallTarget>("system");
  const [driverBusy, setDriverBusy] = useState(false);
  const driverAction = useAction(() => virtualDevice.reload());

  // Keep the chosen scope inside the set this platform actually supports.
  useEffect(() => {
    const targets = virtualDevice.data?.supported_targets;
    if (!targets || targets.length === 0) return;
    if (!targets.includes(installTarget)) {
      setInstallTarget(targets[0] as InstallTarget);
    }
  }, [virtualDevice.data, installTarget]);

  useEffect(() => {
    const data = config.data;
    if (!data) return;
    setForm({
      darkTheme: data.dark_theme,
      deviceName: data.device_name,
      language: data.language,
      controlPort: data.control_port,
      audioPort: data.audio_port,
      launchAtStartup: data.launch_at_startup,
      startMinimized: data.start_minimized,
      minimizeToTray: data.minimize_to_tray,
      errorReporting: data.error_reporting,
      showHelpers: data.show_helpers,
      preferredInputDevice: data.preferred_input_device ?? "",
      preferredInputName: data.preferred_input_name ?? "",
    });
  }, [config.data]);

  const update = (patch: Partial<SettingsPatch>) => setForm((prev) => ({ ...prev, ...patch }));

  const save = () => {
    void action.run(() => api.updateSettings(form));
  };

  const data = config.data;
  const caps = capabilities.data;

  // Virtual device: real driver status plus the scopes this platform supports.
  const vd = virtualDevice.data;
  const scopeOptions: SelectOption[] = (vd?.supported_targets ?? []).map((value) => ({
    value,
    label:
      value === "user" ? t("settings.virtual.scopeUser") : t("settings.virtual.scopeSystem"),
  }));
  const driverInstalled =
    vd?.state === "installed_available" || vd?.state === "installed_disabled";

  /** Run a driver action, then refresh the real status; errors surface inline. */
  const runDriver = (fn: () => Promise<unknown>) => {
    setDriverBusy(true);
    void driverAction.run(fn).finally(() => setDriverBusy(false));
  };

  const languageOptions: SelectOption[] = [
    { value: "system", label: t("settings.systemDefault") },
    { value: "en", label: "English" },
    { value: "de", label: "Deutsch" },
  ];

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
      {config.error && <ErrorNote message={config.error} />}
      {action.error && <ErrorNote message={action.error} />}

      {/* Tab bar: horizontally scrollable so every group stays reachable. */}
      <div className="flex items-center gap-1 overflow-x-auto rounded-lg border border-surface-line bg-surface-raised p-1">
        {TABS.map((entry) => (
          <button
            key={entry.id}
            type="button"
            onClick={() => setTab(entry.id)}
            aria-current={tab === entry.id ? "page" : undefined}
            className={`no-drag shrink-0 rounded-md px-3 py-1.5 text-xs font-medium transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/60 ${
              tab === entry.id
                ? "bg-accent/15 text-accent"
                : "text-content-secondary hover:bg-surface-overlay hover:text-content"
            }`}
          >
            {t(entry.labelKey)}
          </button>
        ))}
      </div>

      {tab === "general" && (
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
                    if (next === "en" || next === "de") setLang(next);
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
      )}

      {tab === "audio" && (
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
      )}

      {tab === "virtual" && (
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
      )}

      {tab === "mixer" && (
        <SettingsGroup title={t("settings.mixer")} description={t("settings.mixerDesc")}>
          <ToggleRow
            label={t("settings.showHelpers")}
            hint={t("settings.showHelpersHint")}
            checked={form.showHelpers ?? false}
            onChange={(next) => update({ showHelpers: next })}
          />
        </SettingsGroup>
      )}

      {tab === "connections" && (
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
      )}

      {tab === "account" && <AccountSettings />}

      {tab === "subscription" && <SubscriptionSettings />}

      {tab === "advanced" && (
        <div className="space-y-4">
          {capabilities.error && <ErrorNote message={capabilities.error} />}
          <ContentSurface title={t("settings.advanced")} description={t("settings.advancedDesc")}>
            <div className="space-y-4">
              <div>
                <div className="stat-label mb-1">{t("settings.deviceId")}</div>
                <StatusBadge tone="neutral">
                  <span className="font-mono">{data?.device_id ?? "—"}</span>
                </StatusBadge>
              </div>
              <div className="grid grid-cols-2 gap-3">
                <StatTile label={t("settings.backend")} value={info.data?.backend ?? caps?.backend ?? "—"} />
                <StatTile
                  label={t("settings.version")}
                  value={<span className="font-mono">{info.data?.version ?? caps?.version ?? "—"}</span>}
                />
              </div>
              <div>
                <div className="stat-label mb-1">{t("settings.notes")}</div>
                {caps && caps.notes.length > 0 ? (
                  <ul className="space-y-1">
                    {caps.notes.map((note) => (
                      <li key={note} className="text-[11px] text-content-muted">
                        {note}
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-[11px] text-content-muted">{t("settings.noNotes")}</p>
                )}
              </div>
            </div>
          </ContentSurface>
        </div>
      )}

      {EDITABLE_TABS.has(tab) && (
        <div className="flex items-center gap-2">
          <EuterpeButton variant="primary" icon={<Check size={14} />} onClick={save} disabled={!data}>
            {t("settings.save")}
          </EuterpeButton>
          <EuterpeButton
            variant="secondary"
            icon={<RotateCcw size={14} />}
            onClick={() => void action.run(async () => { await config.reload(); })}
          >
            {t("settings.discard")}
          </EuterpeButton>
        </div>
      )}
    </div>
  );
}
