/**
 * Local Mixer: every relevant local source as a channel strip.
 *
 * Sources are grouped so the view stays readable: SYSTEM (default input/output
 * and the system mix), APPLICATIONS, VIRTUAL DEVICES and EXTERNAL DEVICES.
 * Background helpers, GPU/WebKit/XPC services and daemons are hidden by default
 * — they are not something a user mixes — but the `show_helpers` setting brings
 * them back, because hiding them unconditionally made the switch a lie.
 *
 * Faders, mute and solo are mixer-level and always available. The OS volume row
 * is only shown when the backend can actually read and write that value. Live
 * meters carry the backend's own status: "not supported" is reserved for a
 * source this backend genuinely cannot meter, while a source that is simply not
 * producing audio right now reads as "no signal" instead of "not supported".
 * Bundle id, pid and device ids are kept in a secondary detail view; the strip
 * itself shows only a readable name.
 */

import { SlidersHorizontal } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import {
  AudioChannel,
  ContentSurface,
  EmptyState,
  ErrorNote,
  StatusBadge,
} from "../../ui";
import { api } from "../../lib/api";
import { channelKey, channelKindKey, formatPercent } from "../../lib/format";
import { useAction, useAudioChangeListener, useLoader, useMeterPoll, useMirrored } from "../../lib/hooks";
import {
  GROUP_ORDER,
  canMuteOf,
  formatGain,
  groupKeyOf,
  groupOf,
  iconFallbackOf,
  isSystemDefaultDevice,
  meterStatusOf,
  meterable,
  osVolumeOf,
  setChannelVolume,
  sortRank,
  statusKeyOf,
  statusToneOf,
  type GroupKey,
} from "../../lib/mixer";
import type {
  AudioSnapshot,
  Capabilities,
  ChannelCommand,
  MeterReading,
  MixerChannel,
} from "../../lib/types";

function Strip({
  channel,
  group,
  osVolume,
  reading,
  meterCapable,
  monitored,
  canMute,
  snapshot,
  onCommand,
  onVolume,
}: {
  channel: MixerChannel;
  group: GroupKey;
  osVolume: number | null;
  reading: MeterReading | undefined;
  meterCapable: boolean;
  monitored: boolean;
  canMute: boolean;
  snapshot: AudioSnapshot | null;
  onCommand: (command: ChannelCommand) => void;
  onVolume: (volume: number) => void;
}) {
  const { t } = useTranslation();
  const [gain, setGain] = useMirrored(channel.gain_db, 0);
  const [volume, setVolume] = useMirrored(osVolume, 0);

  const meterStatus = meterStatusOf(reading, meterCapable, monitored);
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
    if (process) {
      detail.push({ label: t("localMixer.detailPlatform"), value: process.platform });
      if (process.native_app_id) {
        detail.push({ label: t("localMixer.detailNativeId"), value: process.native_app_id });
      }
      // The application entry folds every underlying process; list them all so
      // the detail view shows what the single strip actually represents.
      if (process.process_ids.length > 0) {
        detail.push({
          label: t("localMixer.detailProcesses"),
          value: process.process_ids.join(", "),
        });
      } else if (process.pid != null) {
        detail.push({ label: t("localMixer.detailProcess"), value: String(process.pid) });
      }
      if (process.session_ids.length > 0) {
        detail.push({
          label: t("localMixer.detailSessions"),
          value: String(process.session_ids.length),
        });
      }
      if (process.executable) {
        detail.push({ label: t("localMixer.detailExecutable"), value: process.executable });
      }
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
  const { t } = useTranslation();
  const channels = useLoader(api.channels, 1500);
  const snapshot = useLoader(api.refreshSnapshot, 1500);
  const config = useLoader(api.config);
  const action = useAction(channels.reload);

  // Re-read the OS volume backing every channel when the system reports a
  // change made outside EUTERPE (keyboard volume keys, menu-bar slider).
  useAudioChangeListener(() => {
    snapshot.reload();
    channels.reload();
  });

  const list = channels.data ?? [];
  const capabilities: Capabilities | null = snapshot.data?.capabilities ?? null;
  const showHelpers = config.data?.show_helpers ?? false;

  // Background helpers, GPU/WebKit/XPC services and daemons are hidden by
  // default, but the `show_helpers` setting reveals them.
  const visible = useMemo(
    () => list.filter((channel) => showHelpers || channel.kind !== "helper"),
    [list, showHelpers],
  );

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
      // Input endpoints are never metered automatically. Measuring a
      // microphone requires opening a real capture stream, which makes the
      // device (a connected phone, for example) light up as "in use" in the
      // operating system. EUTERPE therefore leaves input endpoints untouched
      // and never activates a phone's microphone on its own.
      if (channel.id.origin === "local_device" && channel.id.ref_id.direction === "input") {
        continue;
      }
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
      connected: [],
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
    void action.run(() => setChannelVolume(channel, volume));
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
                          meterCapable={meterable(channel, capabilities)}
                          monitored={supportedIds.has(key)}
                          canMute={canMuteOf(channel, capabilities)}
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
