/**
 * Application shell shared by desktop and mobile.
 *
 * The window uses a custom topbar (a Tauri drag region) so the app chrome
 * matches the premium dark-blue design instead of the OS title bar. Navigation
 * is a floating bottom bar built from `NavigationItem`, which keeps every entry
 * exactly the same size so the bar reads as one element.
 */

import {
  Activity,
  AudioLines,
  Bookmark,
  Cpu,
  Download,
  Gauge,
  LayoutDashboard,
  MonitorSpeaker,
  Network,
  Settings,
  SlidersHorizontal,
  Waypoints,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useState } from "react";

import {
  AppTopbar,
  FloatingBottomNavigation,
  NavigationItem,
} from "./components/euterpe";
import { api } from "./lib/api";
import { useLoader } from "./lib/hooks";
import { LANGS, useI18n } from "./lib/i18n";
import { useUpdater } from "./lib/updater";
import DiagnosticsSection from "./sections/DiagnosticsSection";
import DevicesSection from "./sections/DevicesSection";
import LocalMixerSection from "./sections/LocalMixerSection";
import OverviewSection from "./sections/OverviewSection";
import ProfilesSection from "./sections/ProfilesSection";
import RemoteDevicesSection from "./sections/RemoteDevicesSection";
import RemoteMixerSection from "./sections/RemoteMixerSection";
import RoutingSection from "./sections/RoutingSection";
import SettingsSection from "./sections/SettingsSection";
import StreamsSection from "./sections/StreamsSection";

type SectionId =
  | "overview"
  | "local-mixer"
  | "remote-devices"
  | "remote-mixer"
  | "streams"
  | "routing"
  | "devices"
  | "profiles"
  | "diagnostics"
  | "settings";

interface NavItem {
  id: SectionId;
  labelKey: string;
  icon: LucideIcon;
}

const NAV: NavItem[] = [
  { id: "overview", labelKey: "nav.overview", icon: LayoutDashboard },
  { id: "local-mixer", labelKey: "nav.localMixer", icon: SlidersHorizontal },
  { id: "remote-devices", labelKey: "nav.remoteDevices", icon: Network },
  { id: "remote-mixer", labelKey: "nav.remoteMixer", icon: Gauge },
  { id: "streams", labelKey: "nav.streams", icon: AudioLines },
  { id: "routing", labelKey: "nav.routing", icon: Waypoints },
  { id: "devices", labelKey: "nav.devices", icon: MonitorSpeaker },
  { id: "profiles", labelKey: "nav.profiles", icon: Bookmark },
  { id: "diagnostics", labelKey: "nav.diagnostics", icon: Activity },
  { id: "settings", labelKey: "nav.settings", icon: Settings },
];

function SectionView({ id }: { id: SectionId }) {
  switch (id) {
    case "overview":
      return <OverviewSection />;
    case "local-mixer":
      return <LocalMixerSection />;
    case "remote-devices":
      return <RemoteDevicesSection />;
    case "remote-mixer":
      return <RemoteMixerSection />;
    case "streams":
      return <StreamsSection />;
    case "routing":
      return <RoutingSection />;
    case "devices":
      return <DevicesSection />;
    case "profiles":
      return <ProfilesSection />;
    case "diagnostics":
      return <DiagnosticsSection />;
    case "settings":
      return <SettingsSection />;
  }
}

/** Compact EN/DE switch shown in the topbar. */
function LanguageSwitch() {
  const { lang, setLang, t } = useI18n();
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
          onClick={() => setLang(entry.code)}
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

/** Apply the persisted theme preference to the document root. */
function useTheme(dark: boolean | null) {
  useEffect(() => {
    if (dark == null) return;
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);
}

export default function App() {
  const [active, setActive] = useState<SectionId>("overview");
  const info = useLoader(api.appInfo);
  const config = useLoader(api.config);
  const hosting = useLoader(api.hosting, 5000);
  const updater = useUpdater();
  const { t, setLang } = useI18n();

  useTheme(config.data ? config.data.dark_theme : null);

  // Keep the UI language in sync with the persisted backend setting. `system`
  // defers to the OS/browser preference handled by the i18n provider default.
  const configuredLanguage = config.data?.language;
  useEffect(() => {
    if (configuredLanguage === "en" || configuredLanguage === "de") {
      setLang(configuredLanguage);
    }
  }, [configuredLanguage, setLang]);

  // On macOS the traffic lights float over the topbar, so the brand row needs
  // to leave room for them; other platforms get a normal left inset.
  const isMac = info.data?.platform === "macos";

  return (
    <div className="flex h-full flex-col">
      <AppTopbar
        className={isMac ? "pl-[78px]" : "sm:pl-4"}
        brand={
          <>
            <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-accent/15 text-accent">
              <Cpu size={16} />
            </div>
            <div className="min-w-0 leading-tight">
              <div className="text-sm font-semibold tracking-wide text-content">EUTERPE</div>
              <div className="truncate text-[11px] text-content-muted">{t("app.tagline")}</div>
            </div>
          </>
        }
        actions={
          <>
            {updater.status === "available" || updater.status === "downloading" ? (
              <button
                type="button"
                onClick={updater.install}
                disabled={updater.status === "downloading"}
                title={t("app.updateAvailable", { version: updater.version ?? "" })}
                className="no-drag flex items-center gap-1 rounded-md border border-accent/40 bg-accent/15 px-2 py-1 text-[11px] font-semibold text-accent transition-colors hover:bg-accent/25 disabled:opacity-60"
              >
                <Download size={13} />
                {updater.status === "downloading"
                  ? t("app.updating")
                  : t("app.updateAvailable", { version: updater.version ?? "" })}
              </button>
            ) : null}
            <LanguageSwitch />
            <span className="hidden font-mono md:inline">
              {info.data ? `${info.data.deviceName} · ${info.data.platform}` : t("common.loading")}
            </span>
            <span className="flex items-center gap-1.5">
              <span
                className={`h-2 w-2 rounded-full ${
                  hosting.data?.enabled ? "bg-signal-good" : "bg-content-muted/50"
                }`}
              />
              <span className="hidden sm:inline">
                {hosting.data?.enabled ? t("app.hosting") : t("app.notHosting")}
              </span>
            </span>
            {info.data && (
              <span className="hidden font-mono text-content-muted sm:inline">
                v{info.data.version}
              </span>
            )}
          </>
        }
      />

      <main className="min-h-0 flex-1 overflow-y-auto p-3 pb-28 sm:p-4 sm:pb-28">
        <SectionView id={active} />
      </main>

      {/* Floating bottom navigation: uniform items, horizontally scrollable so
          every section stays reachable without a slide-over drawer. */}
      <FloatingBottomNavigation label={t("app.navigation")}>
        {NAV.map((item) => (
          <NavigationItem
            key={item.id}
            icon={item.icon}
            label={t(item.labelKey)}
            active={item.id === active}
            onSelect={() => setActive(item.id)}
          />
        ))}
      </FloatingBottomNavigation>
    </div>
  );
}
