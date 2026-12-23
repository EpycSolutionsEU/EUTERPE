/**
 * Application shell and navigation.
 *
 * The whole application navigation is driven by react-router: every section is
 * a route, the bottom bar renders `NavLink`s and the shell is a layout route
 * that renders the active section through an `Outlet`. The active entry and the
 * address bar therefore always agree, and a section can be linked to directly.
 *
 * A hash router is used on purpose: the desktop shell serves the UI from a
 * custom protocol without a server that could rewrite arbitrary paths back to
 * `index.html`, so path-based routing would break on reload.
 *
 * The window uses a custom topbar (a Tauri drag region) so the app chrome
 * matches the premium dark-blue design instead of the OS title bar. Navigation
 * is a floating bottom bar built from `NavigationItem`, which keeps every entry
 * exactly the same size so the bar reads as one element.
 */

import { Cpu, Download } from "lucide-react";
import { useEffect } from "react";
import { HashRouter, Navigate, Outlet, Route, Routes } from "react-router";
import { useTranslation } from "react-i18next";

import {
  AppTopbar,
  FloatingBottomNavigation,
  NavigationItem,
} from "../ui";
import { api } from "../lib/api";
import { useLoader, useTheme, useUiMotion } from "../lib/hooks";
import { useUpdater } from "../lib/updater";
import { LanguageSwitch } from "./language-switch";
import { NAV } from "./navigation";

/**
 * Shell shared by every route: topbar, the routed section and the bottom bar.
 *
 * It is a layout route rendered once, so the topbar loaders, the theme and the
 * language sync persist while only the section below the `Outlet` changes.
 */
function AppLayout() {
  const info = useLoader(api.appInfo);
  const config = useLoader(api.config);
  const hosting = useLoader(api.hosting, 5000);
  const updater = useUpdater();
  const { t, i18n } = useTranslation();

  useTheme(config.data ? config.data.dark_theme : null);
  // The persisted motion preference covers the whole UI, not just the tray.
  useUiMotion(config.data ? config.data.tray_animations : null);

  // Keep the UI language in sync with the persisted backend setting. `system`
  // defers to the OS/browser preference handled by the i18n default.
  const configuredLanguage = config.data?.language;
  useEffect(() => {
    if (configuredLanguage === "en" || configuredLanguage === "de") {
      void i18n.changeLanguage(configuredLanguage);
    }
  }, [configuredLanguage, i18n]);

  // On macOS the traffic lights float over the topbar, so the brand row needs
  // to leave room for them; other platforms get a normal left inset.
  const isMac = info.data?.platform === "macos";

  return (
    <div className="flex h-full flex-col">
      <AppTopbar
        className={isMac ? "pl-19.5" : "sm:pl-4"}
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
        <Outlet />
      </main>

      {/* Floating bottom navigation: uniform items, horizontally scrollable so
          every section stays reachable without a slide-over drawer. */}
      <FloatingBottomNavigation label={t("app.navigation")}>
        {NAV.map((item) => (
          <NavigationItem key={item.path} to={item.path} icon={item.icon} label={t(item.labelKey)} />
        ))}
      </FloatingBottomNavigation>
    </div>
  );
}

export default function App() {
  return (
    <HashRouter>
      <Routes>
        <Route element={<AppLayout />}>
          <Route index element={<Navigate to="/overview" replace />} />
          {NAV.map((item) => (
            <Route key={item.path} path={item.path} element={item.element} />
          ))}
          <Route path="*" element={<Navigate to="/overview" replace />} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
