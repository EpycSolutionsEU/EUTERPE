/**
 * Local Mixer: every relevant local source as a channel strip.
 *
 * Sources are grouped so the view stays readable: SYSTEM (default input/output
 * and the system mix), APPLICATIONS, VIRTUAL DEVICES and EXTERNAL DEVICES.
 * Background helpers, GPU/WebKit/XPC services and daemons are never listed —
 * they are not something a user mixes.
 *
 * Faders, mute and solo are mixer-level and always available. The OS volume row
 * is only shown when the backend can actually read and write that value. Live
 * meters carry the backend's own status, so a source that cannot be metered is
 * labelled (unsupported / unavailable / permission / error) instead of being
 * drawn as silence. Bundle id, pid and device ids are kept in a secondary
 * detail view; the strip itself shows only a readable name.
 */

import { SlidersHorizontal } from "lucide-react";
import { useMemo } from "react";

import {
  AudioChannel,
  ContentSurface,
  EmptyState,
  ErrorNote,
  StatusBadge,
  type MeterStatus,
  type StatusTone,
} from "../components/euterpe";
import { api } from "../lib/api";
import { channelKey, channelKindKey, formatPercent } from "../lib/format";
import { useAction, useAudioChangeListener, useLoader, useMeterPoll, useMirrored } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type {
  AudioSnapshot,
  Capabilities,
  ChannelCommand,
  ChannelId,
  MeterReading,
  MixerChannel,
} from "../lib/types";

/** The four groups a local channel can belong to, in display order. */
type GroupKey = "system" | "applications" | "virtual" | "external";
const GROUP_ORDER: GroupKey[] = ["system", "applications", "virtual", "external"];

/** Resolve the OS volume that backs a channel, when one exists. */
function osVolumeOf(id: ChannelId, snap: AudioSnapshot | null): number | null {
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
function meterable(channel: MixerChannel, capabilities: Capabilities | null): boolean {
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
function isSystemDefaultDevice(channel: MixerChannel, snap: AudioSnapshot | null): boolean {
  if (!snap || channel.id.origin !== "local_device") return false;
  const ref = channel.id.ref_id;
  return ref.direction === "input"
    ? snap.default_input === ref.id
    : snap.default_output === ref.id;
}

/** The group a channel belongs to. */
function groupOf(channel: MixerChannel, snap: AudioSnapshot | null): GroupKey {
  switch (channel.id.origin) {
    case "local_system":
      return "system";
    case "local_application":
      return "applications";
    case "local_device": {
      if (isSystemDefaultDevice(channel, snap)) return "system";
      const ref = channel.id.ref_id;
      const device = snap?.devices.find((d) => d.id === ref.id && d.direction === ref.direction);
      return device?.is_virtual ? "virtual" : "external";
    }
    default:
      return "external";
  }
}

/** Stable sort key within a group: system mix, then input, then output, then apps. */
function sortRank(channel: MixerChannel): number {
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
function meterStatusOf(reading: MeterReading | undefined, meterable: boolean): MeterStatus {
  if (!meterable) return "unsupported";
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
function statusToneOf(status: MeterStatus): StatusTone {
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
function statusKeyOf(status: MeterStatus): string {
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
function iconFallbackOf(channel: MixerChannel, group: GroupKey): string {
  switch (channel.id.origin) {
    case "local_system":
      return "SYS";
    case "local_application":
      return "APP";
    default:
      return group === "virtual" ? "VIR" : "DEV";
  }
}

/** Translation key for a group header. */
function groupKeyOf(group: GroupKey): string {
  switch (group) {
    case "system":
      return "localMixer.groupSystem";
    case "applications":
      return "localMixer.groupApplications";
    case "virtual":
      return "localMixer.groupVirtualDevices";
    case "external":
      return "localMixer.groupExternalDevices";
  }
}

/** `-12.0 dB`, or `-∞ dB` at the fader floor. */
function formatGain(value: number): string {
  if (value <= -60) return "-∞ dB";
  return `${value > 0 ? "+" : ""}${value.toFixed(1)} dB`;
}

function Strip({
  channel,
  group,
  osVolume,
  reading,
  supported,
  canMute,
  snapshot,
  onCommand,
  onVolume,
}: {
  channel: MixerChannel;
  group: GroupKey;
  osVolume: number | null;
  reading: MeterReading | undefined;
  supported: boolean;
  canMute: boolean;
  snapshot: AudioSnapshot | null;
  onCommand: (command: ChannelCommand) => void;
  onVolume: (volume: number) => void;
}) {
  const { t } = useI18n();
  const [gain, setGain] = useMirrored(channel.gain_db, 0);
  const [volume, setVolume] = useMirrored(osVolume, 0);

  const meterStatus = meterStatusOf(reading, supported);
  const level = reading?.level ?? null;
  const systemDefault = isSystemDefaultDevice(channel, snapshot);

  const subtitle = (() => {
    switch (channel.id.origin) {
      case "local_system":
        return t("channel.system");
      case "local_application":
        return t("channel.application");
      case "local_device": {
        const direction = t(channel.id.ref_id.direction === "input" ? "common.input" : "common.output");
        return systemDefault ? `${t("localMixer.systemDefault")} · ${direction}` : direction;
      }
      default:
        return t(channelKindKey(channel.id));
    }
  })();

  // Secondary, technical rows: ids and process details live here, never on the
  // strip itself.
  const detail: Array<{ label: string; value: string }> = [];
  if (channel.id.origin === "local_application") {
    const processId = channel.id.ref_id;
    const process = snapshot?.processes.find((p) => p.id === processId);
    if (process?.bundle_id) detail.push({ label: t("localMixer.detailBundle"), value: process.bundle_id });
    if (process?.pid != null) {
      detail.push({ label: t("localMixer.detailProcess"), value: String(process.pid) });
    }
    if (process?.executable) {
      detail.push({ label: t("localMixer.detailExecutable"), value: process.executable });
    }
  } else if (channel.id.origin === "local_device") {
    detail.push({ label: t("localMixer.detailDeviceId"), value: channel.id.ref_id.id });
  }

  return (
    <AudioChannel
      icon={channel.icon}
      iconFallback={iconFallbackOf(channel, group)}
      name={channel.name}
      subtitle={subtitle}
      statusTone={statusToneOf(meterStatus)}
      statusLabel={t(statusKeyOf(meterStatus))}
      rms={level?.rms ?? 0}
      peak={level?.peak ?? 0}
      meterStatus={meterStatus}
      gainDb={gain}
      canGain={channel.writable}
      onGainChange={(next) => {
        setGain(next);
        onCommand({ op: "set_gain_db", gain_db: next });
      }}
      gainLabel={t("localMixer.gain")}
      gainReadout={formatGain(gain)}
      muted={channel.muted}
      canMute={canMute}
      onToggleMute={() => onCommand({ op: "set_mute", muted: !channel.muted })}
      muteLabel={channel.muted ? t("common.muted") : t("common.mute")}
      solo={channel.solo}
      onToggleSolo={() => onCommand({ op: "set_solo", solo: !channel.solo })}
      soloLabel={t("localMixer.solo")}
      osVolume={osVolume != null ? volume : null}
      canVolume={channel.writable}
      onVolumeChange={(next) => {
        setVolume(next);
        onVolume(next);
      }}
      volumeLabel={t("localMixer.osVol")}
      volumeReadout={formatPercent(volume, t("common.na"))}
      detail={detail}
      detailToggleLabel={t("localMixer.detailToggle")}
    />
  );
}

export default function LocalMixerSection() {
  const { t } = useI18n();
  const channels = useLoader(api.channels, 1500);
  const snapshot = useLoader(api.refreshSnapshot, 6000);
  const action = useAction(channels.reload);

  // Re-read the OS volume backing every channel when the system reports a
  // change made outside EUTERPE (keyboard volume keys, menu-bar slider).
  useAudioChangeListener(() => {
    snapshot.reload();
    channels.reload();
  });

  const list = channels.data ?? [];
  const capabilities: Capabilities | null = snapshot.data?.capabilities ?? null;

  // Only relevant sources: helpers, GPU/WebKit/XPC services and daemons are
  // filtered out for good — they are never a user's mixing source.
  const visible = useMemo(() => list.filter((channel) => channel.kind !== "helper"), [list]);

  // Applications currently producing audio, so the tap-based meter engine is
  // only asked to monitor sources that can actually show a level.
  const outputtingApps = useMemo(() => {
    const set = new Set<string>();
    for (const process of snapshot.data?.processes ?? []) {
      if (process.is_outputting) set.add(process.id);
    }
    return set;
  }, [snapshot.data]);

  const supportedIds = useMemo(() => {
    const set = new Set<string>();
    for (const channel of visible) {
      if (!meterable(channel, capabilities)) continue;
      if (channel.id.origin === "local_application" && !outputtingApps.has(channel.id.ref_id)) {
        continue;
      }
      set.add(channelKey(channel.id));
    }
    return set;
  }, [visible, capabilities, outputtingApps]);

  const meterSources = useMemo(
    () => visible.filter((channel) => supportedIds.has(channelKey(channel.id))).map((c) => c.id),
    [visible, supportedIds],
  );

  const readings = useMeterPoll(meterSources, meterSources.length > 0);

  const groups = useMemo(() => {
    const buckets: Record<GroupKey, MixerChannel[]> = {
      system: [],
      applications: [],
      virtual: [],
      external: [],
    };
    for (const channel of visible) {
      buckets[groupOf(channel, snapshot.data)].push(channel);
    }
    for (const key of GROUP_ORDER) {
      buckets[key].sort((a, b) => {
        const rank = sortRank(a) - sortRank(b);
        if (rank !== 0) return rank;
        const byName = a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
        if (byName !== 0) return byName;
        return channelKey(a.id).localeCompare(channelKey(b.id));
      });
    }
    return buckets;
  }, [visible, snapshot.data]);

  const runCommand = (channel: MixerChannel, command: ChannelCommand) => {
    void action.run(() => api.applyChannelCommand(channel.id, command));
  };

  const runVolume = (channel: MixerChannel, volume: number) => {
    void action.run(() => {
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
    });
  };

  const canMuteOf = (channel: MixerChannel): boolean => {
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
  };

  return (
    <div className="space-y-4">
      {channels.error && <ErrorNote message={channels.error} />}
      {action.error && <ErrorNote message={action.error} />}

      <ContentSurface
        title={t("localMixer.title")}
        description={t("localMixer.desc")}
        actions={
          <StatusBadge tone="accent">
            {t(visible.length === 1 ? "localMixer.channelsOne" : "localMixer.channelsMany", {
              count: visible.length,
            })}
          </StatusBadge>
        }
      >
        {visible.length === 0 ? (
          <EmptyState
            icon={<SlidersHorizontal size={22} />}
            title={t("localMixer.noSources")}
            hint={t("localMixer.noSourcesHint")}
          />
        ) : (
          <div className="space-y-6">
            {GROUP_ORDER.map((group) => {
              const members = groups[group];
              if (members.length === 0) return null;
              return (
                <section key={group} className="space-y-3">
                  <div className="flex items-center gap-2">
                    <h3 className="text-[11px] font-semibold uppercase tracking-wide text-content-muted">
                      {t(groupKeyOf(group))}
                    </h3>
                    <span className="text-[11px] text-content-muted">{members.length}</span>
                    <div className="h-px flex-1 bg-surface-line" />
                  </div>
                  <div className="grid auto-rows-fr grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
                    {members.map((channel) => {
                      const key = channelKey(channel.id);
                      return (
                        <Strip
                          key={key}
                          channel={channel}
                          group={group}
                          osVolume={osVolumeOf(channel.id, snapshot.data)}
                          reading={readings[key]}
                          supported={supportedIds.has(key)}
                          canMute={canMuteOf(channel)}
                          snapshot={snapshot.data}
                          onCommand={(command) => runCommand(channel, command)}
                          onVolume={(volume) => runVolume(channel, volume)}
                        />
                      );
                    })}
                  </div>
                </section>
              );
            })}
          </div>
        )}
      </ContentSurface>
    </div>
  );
}
