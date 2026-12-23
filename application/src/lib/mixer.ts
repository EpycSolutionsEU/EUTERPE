/**
 * Pure helpers shared by the local mixer views.
 *
 * The full local mixer section and the Windows tray mixer read the same
 * backend snapshot, so the mapping from a channel to its OS volume, its meter
 * capability or its status label lives here once and cannot drift between the
 * two surfaces.
 */

import type { MeterStatus, StatusTone } from "../ui";
import { api } from "./api";
import type { AudioSnapshot, Capabilities, ChannelId, MeterReading, MixerChannel } from "./types";

/** The groups a local channel can belong to, in display order. */
export type GroupKey = "system" | "applications" | "virtual" | "connected" | "external";
export const GROUP_ORDER: GroupKey[] = [
  "system",
  "applications",
  "virtual",
  "connected",
  "external",
];

/** Resolve the OS volume that backs a channel, when one exists. */
export function osVolumeOf(id: ChannelId, snap: AudioSnapshot | null): number | null {
  if (!snap) return null;
  switch (id.origin) {
    case "local_system":
      return snap.master_volume;
    case "local_device": {
      const device = snap.devices.find(
        (d) => d.id === id.ref_id.id && d.direction === id.ref_id.direction,
      );
      return device?.volume ?? null;
    }
    case "local_application": {
      const process = snap.processes.find((p) => p.id === id.ref_id);
      return process?.volume ?? null;
    }
    case "remote_incoming":
    case "remote_outgoing":
      return null;
  }
}

/** True when the backend advertises that it can capture a level for this channel. */
export function meterable(channel: MixerChannel, capabilities: Capabilities | null): boolean {
  if (!capabilities) return false;
  switch (channel.id.origin) {
    case "local_system":
      return capabilities.output_metering;
    case "local_device":
      return channel.id.ref_id.direction === "input"
        ? capabilities.input_metering
        : capabilities.output_metering;
    case "local_application":
      return capabilities.output_metering;
    case "remote_incoming":
    case "remote_outgoing":
      return false;
  }
}

/** True when this channel is the host's current system default endpoint. */
export function isSystemDefaultDevice(channel: MixerChannel, snap: AudioSnapshot | null): boolean {
  if (!snap || channel.id.origin !== "local_device") return false;
  const ref = channel.id.ref_id;
  return ref.direction === "input"
    ? snap.default_input === ref.id
    : snap.default_output === ref.id;
}

/** The group a channel belongs to. */
export function groupOf(channel: MixerChannel, snap: AudioSnapshot | null): GroupKey {
  switch (channel.id.origin) {
    case "local_system":
      return "system";
    case "local_application":
      return "applications";
    case "local_device": {
      const ref = channel.id.ref_id;
      const device = snap?.devices.find((d) => d.id === ref.id && d.direction === ref.direction);
      // Bluetooth endpoints always live under "Connected devices", even when
      // they are the system default, so wireless devices stay together.
      if (device?.is_bluetooth) return "connected";
      if (isSystemDefaultDevice(channel, snap)) return "system";
      return device?.is_virtual ? "virtual" : "external";
    }
    default:
      return "external";
  }
}

/** Stable sort key within a group: system mix, then input, then output, then apps. */
export function sortRank(channel: MixerChannel): number {
  switch (channel.id.origin) {
    case "local_system":
      return 0;
    case "local_device":
      return channel.id.ref_id.direction === "input" ? 1 : 2;
    default:
      return 3;
  }
}

/** Map a backend reading (or its absence) to the meter component's state. */
export function meterStatusOf(
  reading: MeterReading | undefined,
  meterCapable: boolean,
  monitored: boolean,
): MeterStatus {
  // The backend cannot meter this kind of source at all on this host.
  if (!meterCapable) return "unsupported";
  // The backend can meter it, but it is not being polled right now (for example
  // an application that is currently silent) — that is "no signal", not a
  // missing feature.
  if (!monitored) return "idle";
  if (!reading) return "unavailable";
  switch (reading.status) {
    case "ok": {
      const level = reading.level;
      return level && (level.peak > 0.0001 || level.rms > 0.0001) ? "active" : "idle";
    }
    case "no_permission":
      return "no_permission";
    case "unsupported":
      return "unsupported";
    case "error":
      return "error";
    case "unavailable":
      return "unavailable";
  }
}

/** Tone for the status indicator that explains the meter state. */
export function statusToneOf(status: MeterStatus): StatusTone {
  switch (status) {
    case "active":
      return "good";
    case "idle":
      return "neutral";
    case "error":
      return "bad";
    default:
      return "warn";
  }
}

/** Translation key for a meter status label. */
export function statusKeyOf(status: MeterStatus): string {
  switch (status) {
    case "active":
      return "localMixer.statusActive";
    case "idle":
      return "localMixer.statusIdle";
    case "unsupported":
      return "localMixer.statusUnsupported";
    case "no_permission":
      return "localMixer.statusNoPermission";
    case "unavailable":
      return "localMixer.statusUnavailable";
    case "error":
      return "localMixer.statusError";
  }
}

/** Short text for the icon slot when no application icon is available. */
export function iconFallbackOf(channel: MixerChannel, group: GroupKey): string {
  switch (channel.id.origin) {
    case "local_system":
      return "SYS";
    case "local_application":
      return "APP";
    default:
      if (group === "virtual") return "VIR";
      if (group === "connected") return "BT";
      return "DEV";
  }
}

/** Translation key for a group header. */
export function groupKeyOf(group: GroupKey): string {
  switch (group) {
    case "system":
      return "localMixer.groupSystem";
    case "applications":
      return "localMixer.groupApplications";
    case "virtual":
      return "localMixer.groupVirtualDevices";
    case "connected":
      return "localMixer.groupConnectedDevices";
    case "external":
      return "localMixer.groupExternalDevices";
  }
}

/** `-12.0 dB`, or `-∞ dB` at the fader floor. */
export function formatGain(value: number): string {
  if (value <= -60) return "-∞ dB";
  return `${value > 0 ? "+" : ""}${value.toFixed(1)} dB`;
}

/** True when this channel's mute state can be written through the backend. */
export function canMuteOf(channel: MixerChannel, capabilities: Capabilities | null): boolean {
  switch (channel.id.origin) {
    case "local_device":
      return capabilities?.device_mute ?? false;
    case "local_application":
      return capabilities?.per_process_mute ?? false;
    case "local_system":
      return capabilities?.master_volume ?? false;
    default:
      return true;
  }
}

/** Write an OS volume to whichever endpoint backs the channel. */
export function setChannelVolume(channel: MixerChannel, volume: number): Promise<unknown> {
  switch (channel.id.origin) {
    case "local_system":
      return api.setMasterVolume(volume);
    case "local_device": {
      const ref = channel.id.ref_id;
      return api.setDeviceVolume(ref.id, ref.direction, volume);
    }
    case "local_application":
      return api.setProcessVolume(channel.id.ref_id, volume);
    default:
      return Promise.resolve();
  }
}
