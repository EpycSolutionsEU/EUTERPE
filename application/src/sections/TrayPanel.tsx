/**
 * Windows tray mixer surface.
 *
 * The Windows counterpart of the macOS menu-bar mixer. The tray popup renders
 * this component instead of the full application shell (see `main.tsx`), so the
 * always-reachable mixer fits the compact 340x520 popup while reusing the exact
 * same Tauri commands, mapping helpers and design-system components as the
 * local mixer section.
 *
 * Rows are laid out like the macOS panel — icon, name, live level, OS volume
 * and mute — but as a compact single-column list. Background helpers are left
 * out: a tray glance should show the sources a user actually mixes.
 */

import { SlidersHorizontal, Volume2, VolumeX } from "lucide-react";
import { useMemo } from "react";

import {
  AudioPeakMeter,
  AudioStatusIndicator,
  EuterpeIconButton,
  EuterpeSlider,
  ErrorNote,
  StatusBadge,
} from "../components/euterpe";
import { api } from "../lib/api";
import { channelKey, channelKindKey, formatPercent } from "../lib/format";
import { useAction, useAudioChangeListener, useLoader, useMeterPoll, useMirrored, useTheme } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import {
  canMuteOf,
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
} from "../lib/mixer";
import type {
  AudioSnapshot,
  Capabilities,
  ChannelCommand,
  MeterReading,
  MixerChannel,
} from "../lib/types";

function TrayRow({
  channel,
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
  osVolume: number | null;
  reading: MeterReading | undefined;
  meterCapable: boolean;
  monitored: boolean;
  canMute: boolean;
  snapshot: AudioSnapshot | null;
  onCommand: (command: ChannelCommand) => void;
  onVolume: (volume: number) => void;
}) {
  const { t } = useI18n();
  const [volume, setVolume] = useMirrored(osVolume, 0);

  const meterStatus = meterStatusOf(reading, meterCapable, monitored);
  const level = reading?.level ?? null;
  const hasVolume = osVolume != null;

  const subtitle = (() => {
    switch (channel.id.origin) {
      case "local_system":
        return t("channel.system");
      case "local_application":
        return t("channel.application");
      case "local_device": {
        const direction = t(channel.id.ref_id.direction === "input" ? "common.input" : "common.output");
        return isSystemDefaultDevice(channel, snapshot)
          ? `${t("localMixer.systemDefault")} · ${direction}`
          : direction;
      }
      default:
        return t(channelKindKey(channel.id));
    }
  })();

  const muteLabel = channel.muted ? t("common.muted") : t("common.mute");

  return (
    <div className="rounded-md border border-surface-line bg-surface-overlay p-2">
      <div className="flex items-center gap-2">
        {channel.icon ? (
          <img src={channel.icon} alt="" className="h-5 w-5 shrink-0 rounded" draggable={false} />
        ) : (
          <span className="grid h-5 w-5 shrink-0 place-items-center rounded bg-surface-raised text-[9px] font-semibold text-content-muted">
            {iconFallbackOf(channel, groupOf(channel, snapshot))}
          </span>
        )}
        <div className="min-w-0 flex-1">
          <div className="truncate text-xs font-medium text-content" title={channel.name}>
            {channel.name}
          </div>
          <div className="truncate text-[10px] text-content-muted">{subtitle}</div>
        </div>
        <AudioStatusIndicator
          tone={statusToneOf(meterStatus)}
          label={t(statusKeyOf(meterStatus))}
          className="shrink-0"
        />
        <EuterpeIconButton
          size="sm"
          variant={channel.muted ? "destructive" : "ghost"}
          label={muteLabel}
          disabled={!canMute}
          aria-pressed={channel.muted}
          onClick={() => onCommand({ op: "set_mute", muted: !channel.muted })}
        >
          {channel.muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
        </EuterpeIconButton>
      </div>

      <div className="mt-1.5 flex items-center gap-2">
        <AudioPeakMeter peak={level?.peak ?? 0} status={meterStatus} className="flex-1" />
        <span className="w-10 shrink-0 text-right font-mono text-[10px] text-content-secondary">
          {hasVolume ? formatPercent(volume, t("common.na")) : "—"}
        </span>
      </div>

      {hasVolume && (
        <EuterpeSlider
          className="mt-1.5"
          value={volume}
          onChange={(next) => {
            setVolume(next);
            onVolume(next);
          }}
          min={0}
          max={1}
          step={0.01}
          disabled={!channel.writable}
          label={t("localMixer.osVol")}
        />
      )}
    </div>
  );
}

export default function TrayPanel() {
  const { t } = useI18n();
  const channels = useLoader(api.channels, 1500);
  const snapshot = useLoader(api.refreshSnapshot, 6000);
  const config = useLoader(api.config);
  const action = useAction(channels.reload);

  // The popup is its own webview, so it applies the persisted theme itself.
  useTheme(config.data ? config.data.dark_theme : null);

  // Re-read the OS volume backing every channel when the system reports a
  // change made outside EUTERPE (keyboard volume keys, the main window).
  useAudioChangeListener(() => {
    snapshot.reload();
    channels.reload();
  });

  const list = channels.data ?? [];
  const capabilities: Capabilities | null = snapshot.data?.capabilities ?? null;

  // The tray panel never shows background helpers or daemons.
  const visible = useMemo(() => list.filter((channel) => channel.kind !== "helper"), [list]);

  // Only sources the backend can meter and that are actually outputting are
  // polled, exactly like the full mixer, so the popup stays cheap.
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

  // System mix first, then inputs, outputs and applications last.
  const rows = useMemo(
    () =>
      [...visible].sort((a, b) => {
        const rank = sortRank(a) - sortRank(b);
        if (rank !== 0) return rank;
        const byName = a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
        if (byName !== 0) return byName;
        return channelKey(a.id).localeCompare(channelKey(b.id));
      }),
    [visible],
  );

  const runCommand = (channel: MixerChannel, command: ChannelCommand) => {
    void action.run(() => api.applyChannelCommand(channel.id, command));
  };

  const runVolume = (channel: MixerChannel, volume: number) => {
    void action.run(() => setChannelVolume(channel, volume));
  };

  return (
    <div className="flex h-full flex-col bg-surface text-content">
      <header className="flex shrink-0 items-center justify-between gap-2 border-b border-surface-line px-3 py-2">
        <div className="flex items-center gap-2">
          <SlidersHorizontal size={14} className="text-accent" />
          <span className="text-xs font-semibold uppercase tracking-wide text-content-secondary">
            {t("localMixer.title")}
          </span>
        </div>
        <StatusBadge tone="accent">{rows.length}</StatusBadge>
      </header>

      <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto p-2">
        {channels.error && <ErrorNote message={channels.error} />}
        {action.error && <ErrorNote message={action.error} />}

        {rows.length === 0 ? (
          <p className="px-2 py-6 text-center text-xs text-content-muted">{t("localMixer.noSources")}</p>
        ) : (
          rows.map((channel) => {
            const key = channelKey(channel.id);
            return (
              <TrayRow
                key={key}
                channel={channel}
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
          })
        )}
      </div>
    </div>
  );
}
