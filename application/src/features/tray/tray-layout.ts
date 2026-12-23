/**
 * Tray layout constants and helpers shared by the panel container and its rows.
 */

import { channelKey } from "../../lib/format";
import { sortRank } from "../../lib/mixer";
import type {
  AudioSnapshot,
  Capabilities,
  MixerChannel,
  RowDensity,
  TrayConfig,
} from "../../lib/types";

/** Highest per-application boost factor the backend accepts. */
export const MAX_BOOST = 4;

/** Default layout used until the persisted one has loaded. */
export const DEFAULT_TRAY: TrayConfig = {
  density: "comfortable",
  pinned: [],
  ignored: [],
  order: [],
};

/** Row padding and vertical rhythm per density step. */
export const DENSITY: Record<RowDensity, { pad: string; gap: string }> = {
  compact: { pad: "p-1.5", gap: "gap-1" },
  comfortable: { pad: "p-2", gap: "gap-1.5" },
  spacious: { pad: "p-3", gap: "gap-2.5" },
};

export const DENSITIES: RowDensity[] = ["compact", "comfortable", "spacious"];

/** True when a boost above 100% can be applied to this channel. */
export function canBoostOf(
  channel: MixerChannel,
  capabilities: Capabilities | null,
): boolean {
  return (
    (capabilities?.volume_boost ?? false) &&
    channel.id.origin === "local_application"
  );
}

/** True when this channel can be routed to a chosen output endpoint. */
export function canRouteOf(
  channel: MixerChannel,
  capabilities: Capabilities | null,
): boolean {
  return (
    (capabilities?.per_process_routing ?? false) &&
    channel.id.origin === "local_application"
  );
}

/** True when a channel should stay in view while a device tab is selected. */
export function matchesTab(
  channel: MixerChannel,
  deviceId: string,
  snapshot: AudioSnapshot | null,
): boolean {
  switch (channel.id.origin) {
    // The system mix accompanies every device so it stays reachable.
    case "local_system":
      return true;
    case "local_device":
      return channel.id.ref_id.id === deviceId;
    case "local_application": {
      const device = snapshot?.devices.find((d) => d.id === deviceId);
      return device?.direction === "output";
    }
    default:
      return false;
  }
}

/** Order rows by pin, then explicit order, then the natural mixer order. */
export function sortRows(
  rows: MixerChannel[],
  tray: TrayConfig,
): MixerChannel[] {
  const pinned = new Set(tray.pinned);
  const orderIndex = new Map(tray.order.map((key, index) => [key, index]));
  return [...rows].sort((a, b) => {
    const keyA = channelKey(a.id);
    const keyB = channelKey(b.id);
    const pinnedA = pinned.has(keyA);
    const pinnedB = pinned.has(keyB);
    if (pinnedA !== pinnedB) return pinnedA ? -1 : 1;
    const orderA = orderIndex.get(keyA);
    const orderB = orderIndex.get(keyB);
    if (orderA != null && orderB != null) return orderA - orderB;
    if (orderA != null) return -1;
    if (orderB != null) return 1;
    const rank = sortRank(a) - sortRank(b);
    if (rank !== 0) return rank;
    const byName = a.name.localeCompare(b.name, undefined, {
      sensitivity: "base",
    });
    return byName !== 0 ? byName : keyA.localeCompare(keyB);
  });
}
