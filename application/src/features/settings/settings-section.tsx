/**
 * Settings: persistent application configuration, grouped into tabs so related
 * options stay discoverable. Editable values are collected into a partial patch
 * and applied together with "Save". Read-only panels render live backend data
 * only: no account, subscription or invoice value is fabricated here.
 *
 * The whole view is built from the EUTERPE component system: form controls,
 * settings scaffolding and status feedback all come from `../../ui`, so this
 * screen no longer styles any control on its own.
 */

import { Check, RotateCcw } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { ErrorNote, EuterpeButton } from "../../ui";
import { api } from "../../lib/api";
import { useAction, useLoader } from "../../lib/hooks";
import type { InstallTarget, SettingsPatch } from "../../lib/types";
import AccountSettings from "./account-settings";
import SubscriptionSettings from "./subscription-settings";
import { AdvancedTab } from "./advanced-tab";
import { AudioTab } from "./audio-tab";
import { ConnectionsTab } from "./connections-tab";
import { DuckingSettings } from "./ducking-settings";
import { GeneralTab } from "./general-tab";
import { MixerTab } from "./mixer-tab";
import { ShortcutsTab } from "./shortcuts-tab";
import { VirtualDeviceTab } from "./virtual-device-tab";

type TabId =
  | "general"
  | "audio"
  | "ducking"
  | "virtual"
  | "mixer"
  | "shortcuts"
  | "connections"
  | "account"
  | "subscription"
  | "advanced";

const TABS: Array<{ id: TabId; labelKey: string }> = [
  { id: "general", labelKey: "settings.tabs.general" },
  { id: "audio", labelKey: "settings.tabs.audio" },
  { id: "ducking", labelKey: "settings.tabs.ducking" },
  { id: "virtual", labelKey: "settings.tabs.virtual" },
  { id: "mixer", labelKey: "settings.tabs.mixer" },
  { id: "shortcuts", labelKey: "settings.tabs.shortcuts" },
  { id: "connections", labelKey: "settings.tabs.connections" },
  { id: "account", labelKey: "settings.tabs.account" },
  { id: "subscription", labelKey: "settings.tabs.subscription" },
  { id: "advanced", labelKey: "settings.tabs.advanced" },
];

/** Tabs that actually edit the configuration, so "Save" is shown for them only. */
const EDITABLE_TABS = new Set<TabId>(["general", "audio", "mixer", "connections"]);

export default function SettingsSection() {
  const { t } = useTranslation();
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
      trayAnimations: data.tray_animations,
      preferredInputDevice: data.preferred_input_device ?? "",
      preferredInputName: data.preferred_input_name ?? "",
    });
  }, [config.data]);

  const update = (patch: Partial<SettingsPatch>) => setForm((prev) => ({ ...prev, ...patch }));

  const save = () => {
    void action.run(() => api.updateSettings(form));
  };

  const data = config.data;

  /** Run a driver action, then refresh the real status; errors surface inline. */
  const runDriver = (fn: () => Promise<unknown>) => {
    setDriverBusy(true);
    void driverAction.run(fn).finally(() => setDriverBusy(false));
  };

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

      {tab === "general" && <GeneralTab form={form} update={update} />}

      {tab === "audio" && (
        <AudioTab form={form} update={update} capabilities={capabilities} snapshot={snapshot} />
      )}

      {tab === "ducking" && <DuckingSettings />}

      {tab === "virtual" && (
        <VirtualDeviceTab
          virtualDevice={virtualDevice}
          driverAction={driverAction}
          driverBusy={driverBusy}
          runDriver={runDriver}
          installTarget={installTarget}
          setInstallTarget={setInstallTarget}
        />
      )}

      {tab === "mixer" && <MixerTab form={form} update={update} />}

      {tab === "shortcuts" && <ShortcutsTab />}

      {tab === "connections" && <ConnectionsTab form={form} update={update} />}

      {tab === "account" && <AccountSettings />}

      {tab === "subscription" && <SubscriptionSettings />}

      {tab === "advanced" && (
        <AdvancedTab capabilities={capabilities} config={config} info={info} />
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
