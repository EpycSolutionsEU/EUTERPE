/**
 * Route table for the application shell.
 *
 * Every routable section is listed here once, in the order shown in the bottom
 * navigation bar. `app.tsx` turns this table into router routes and navigation
 * entries, so adding a section only means adding one entry.
 */

import {
  Activity,
  AudioLines,
  Bookmark,
  Gauge,
  LayoutDashboard,
  MonitorSpeaker,
  Network,
  Settings,
  SlidersHorizontal,
  Waypoints,
  type LucideIcon,
} from "lucide-react";
import type { ReactElement } from "react";

import DiagnosticsSection from "../features/diagnostics/diagnostics-section";
import DevicesSection from "../features/devices/devices-section";
import LocalMixerSection from "../features/mixer/local-mixer-section";
import OverviewSection from "../features/overview/overview-section";
import ProfilesSection from "../features/profiles/profiles-section";
import RemoteDevicesSection from "../features/devices/remote-devices-section";
import RemoteMixerSection from "../features/mixer/remote-mixer-section";
import RoutingSection from "../features/routing/routing-section";
import SettingsSection from "../features/settings/settings-section";
import StreamsSection from "../features/streams/streams-section";

export interface NavItem {
  /** Route path, also used as the `NavLink` target. */
  path: string;
  labelKey: string;
  icon: LucideIcon;
  element: ReactElement;
}

/** Every routable section, in the order shown in the bottom bar. */
export const NAV: NavItem[] = [
  { path: "/overview", labelKey: "nav.overview", icon: LayoutDashboard, element: <OverviewSection /> },
  { path: "/local-mixer", labelKey: "nav.localMixer", icon: SlidersHorizontal, element: <LocalMixerSection /> },
  { path: "/remote-devices", labelKey: "nav.remoteDevices", icon: Network, element: <RemoteDevicesSection /> },
  { path: "/remote-mixer", labelKey: "nav.remoteMixer", icon: Gauge, element: <RemoteMixerSection /> },
  { path: "/streams", labelKey: "nav.streams", icon: AudioLines, element: <StreamsSection /> },
  { path: "/routing", labelKey: "nav.routing", icon: Waypoints, element: <RoutingSection /> },
  { path: "/devices", labelKey: "nav.devices", icon: MonitorSpeaker, element: <DevicesSection /> },
  { path: "/profiles", labelKey: "nav.profiles", icon: Bookmark, element: <ProfilesSection /> },
  { path: "/diagnostics", labelKey: "nav.diagnostics", icon: Activity, element: <DiagnosticsSection /> },
  { path: "/settings", labelKey: "nav.settings", icon: Settings, element: <SettingsSection /> },
];
