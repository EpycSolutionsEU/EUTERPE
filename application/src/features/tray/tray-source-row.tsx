/**
 * Single source row inside the tray mixer panel.
 */

import {
  ArrowDown,
  ArrowUp,
  Check,
  EyeOff,
  GripVertical,
  MoreHorizontal,
  Pin,
  Route as RouteIcon,
  Volume2,
  VolumeX,
  Zap,
} from "lucide-react";
import type { DragEvent, KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import {
  AudioPeakMeter,
  cn,
  DropdownMenuItem,
  EuterpeIconButton,
  EuterpeSlider,
  focusRing,
  Popover,
  Tooltip,
  type StatusTone,
} from "../../ui";
import { channelKey } from "../../lib/format";
import { useMirrored } from "../../lib/hooks";
import {
  groupOf,
  iconFallbackOf,
  isSystemDefaultDevice,
  meterStatusOf,
  statusKeyOf,
  statusToneOf,
} from "../../lib/mixer";
import type {
  AudioDevice,
  AudioSnapshot,
  Capabilities,
  ChannelCommand,
  MeterReading,
  MixerChannel,
  RowDensity,
} from "../../lib/types";

import { DENSITY, MAX_BOOST } from "./tray-layout";

/** Status tone to a bare dot colour, for the compact status indicator. */
const TONE_DOT: Record<StatusTone, string> = {
  neutral: "bg-content-muted",
  accent: "bg-accent",
  good: "bg-signal-good",
  warn: "bg-signal-warn",
  bad: "bg-signal-bad",
};

interface TrayRowProps {
  channel: MixerChannel;
  index: number;
  count: number;
  density: RowDensity;
  snapshot: AudioSnapshot | null;
  capabilities: Capabilities | null;
  osVolume: number | null;
  reading: MeterReading | undefined;
  meterCapable: boolean;
  monitored: boolean;
  canMute: boolean;
  canBoost: boolean;
  canRoute: boolean;
  outputDevices: AudioDevice[];
  pinned: boolean;
  ignored: boolean;
  editMode: boolean;
  focused: boolean;
  setRef: (el: HTMLDivElement | null) => void;
  onFocus: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLDivElement>) => void;
  onCommand: (command: ChannelCommand) => void;
  onVolume: (volume: number) => void;
  onRoute: (device: AudioDevice) => void;
  onTogglePin: () => void;
  onToggleIgnore: () => void;
  onReorder: (delta: number) => void;
  onDragStart: () => void;
  onDragOver: (event: DragEvent<HTMLDivElement>) => void;
  onDrop: () => void;
}

export function TrayRow({
  channel,
  index,
  count,
  density,
  snapshot,
  osVolume,
  reading,
  meterCapable,
  monitored,
  canMute,
  canBoost,
  canRoute,
  outputDevices,
  pinned,
  ignored,
  editMode,
  focused,
  setRef,
  onFocus,
  onKeyDown,
  onCommand,
  onVolume,
  onRoute,
  onTogglePin,
  onToggleIgnore,
  onReorder,
  onDragStart,
  onDragOver,
  onDrop,
}: TrayRowProps) {
  const { t } = useTranslation();
  const [volume, setVolume] = useMirrored(osVolume, 0);

  const meterStatus = meterStatusOf(reading, meterCapable, monitored);
  const statusLabel = t(statusKeyOf(meterStatus));
  const level = reading?.level ?? null;
  const hasVolume = osVolume != null;
  const maxVolume = canBoost ? MAX_BOOST : 1;

  const subtitle = (() => {
    switch (channel.id.origin) {
      case "local_system":
        return t("channel.system");
      case "local_application":
        return t("channel.application");
      case "local_device": {
        const direction = t(
          channel.id.ref_id.direction === "input"
            ? "common.input"
            : "common.output",
        );
        return isSystemDefaultDevice(channel, snapshot)
          ? `${t("localMixer.systemDefault")} · ${direction}`
          : direction;
      }
      default:
        return t(channelKey(channel.id));
    }
  })();

  const muteLabel = channel.muted ? t("common.muted") : t("common.mute");
  const boostLabel = t("tray.boostLevel", { factor: Math.round(volume) });

  const applyVolume = (next: number) => {
    setVolume(next);
    onVolume(next);
  };

  return (
    <div
      ref={setRef}
      role="group"
      aria-label={channel.name}
      tabIndex={focused ? 0 : -1}
      onFocus={onFocus}
      onKeyDown={onKeyDown}
      onDragOver={onDragOver}
      onDrop={onDrop}
      className={cn(
        "rounded-md border bg-surface-overlay transition-colors motion-reduce:transition-none",
        ignored
          ? "border-dashed border-surface-line opacity-60"
          : "border-surface-line",
        pinned && !ignored && "border-accent/40",
        focused && "ring-1 ring-accent/60",
        DENSITY[density].pad,
      )}
    >
      <div className="flex items-center gap-2">
        {editMode && (
          <span
            draggable
            role="button"
            tabIndex={-1}
            aria-label={t("tray.dragHandle")}
            onDragStart={(event) => {
              event.dataTransfer.effectAllowed = "move";
              onDragStart();
            }}
            className="no-drag -ml-1 cursor-grab text-content-muted hover:text-content active:cursor-grabbing"
          >
            <GripVertical size={14} />
          </span>
        )}

        {channel.icon ? (
          <img
            src={channel.icon}
            alt=""
            className="h-5 w-5 shrink-0 rounded"
            draggable={false}
          />
        ) : (
          <span className="grid h-5 w-5 shrink-0 place-items-center rounded bg-surface-raised text-[9px] font-semibold text-content-muted">
            {iconFallbackOf(channel, groupOf(channel, snapshot))}
          </span>
        )}

        <div className="min-w-0 flex-1">
          <div
            className="truncate text-xs font-medium text-content"
            title={channel.name}
          >
            {channel.name}
          </div>
          <div className="truncate text-[10px] text-content-muted">
            {subtitle}
          </div>
        </div>

        {pinned && (
          <Pin size={12} className="shrink-0 text-accent" aria-hidden="true" />
        )}
        <Tooltip label={statusLabel}>
          <span
            role="img"
            aria-label={statusLabel}
            className={cn(
              "h-2 w-2 shrink-0 rounded-full",
              TONE_DOT[statusToneOf(meterStatus)],
            )}
          />
        </Tooltip>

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

        <Popover
          align="end"
          className="w-44 p-1"
          trigger={({ onClick, "aria-expanded": expanded }) => (
            <EuterpeIconButton
              size="sm"
              label={t("tray.menu")}
              aria-expanded={expanded}
              onClick={onClick}
            >
              <MoreHorizontal size={14} />
            </EuterpeIconButton>
          )}
        >
          <DropdownMenuItem icon={<Pin size={13} />} onSelect={onTogglePin}>
            {pinned ? t("tray.unpin") : t("tray.pin")}
          </DropdownMenuItem>
          <DropdownMenuItem
            icon={<EyeOff size={13} />}
            onSelect={onToggleIgnore}
          >
            {ignored ? t("tray.restore") : t("tray.ignore")}
          </DropdownMenuItem>
          {editMode && (
            <>
              <DropdownMenuItem
                icon={<ArrowUp size={13} />}
                disabled={index === 0}
                onSelect={() => onReorder(-1)}
              >
                {t("tray.moveUp")}
              </DropdownMenuItem>
              <DropdownMenuItem
                icon={<ArrowDown size={13} />}
                disabled={index === count - 1}
                onSelect={() => onReorder(1)}
              >
                {t("tray.moveDown")}
              </DropdownMenuItem>
            </>
          )}
        </Popover>
      </div>

      <div
        className={cn(
          "flex items-center gap-2",
          editMode
            ? "mt-1"
            : DENSITY[density].gap === "gap-1"
              ? "mt-1"
              : "mt-1.5",
        )}
      >
        <AudioPeakMeter
          peak={level?.peak ?? 0}
          status={meterStatus}
          className="flex-1"
        />
        <span className="w-10 shrink-0 text-right font-mono text-[10px] text-content-secondary">
          {hasVolume ? `${Math.round(volume * 100)}%` : "—"}
        </span>
      </div>

      {hasVolume && (
        <div className="mt-1.5 flex items-center gap-2">
          <EuterpeSlider
            className="flex-1"
            value={volume}
            onChange={applyVolume}
            min={0}
            max={maxVolume}
            step={0.01}
            disabled={!channel.writable}
            label={t("localMixer.osVol")}
          />
          {canBoost && (
            <Popover
              align="end"
              className="w-36 p-1"
              trigger={({ onClick, "aria-expanded": expanded }) => (
                <button
                  type="button"
                  onClick={onClick}
                  aria-expanded={expanded}
                  aria-label={t("tray.boost")}
                  aria-pressed={volume > 1}
                  className={cn(
                    "no-drag shrink-0 rounded-md border px-1.5 text-[10px] font-medium transition-colors motion-reduce:transition-none",
                    focusRing,
                    volume > 1
                      ? "border-accent/40 bg-accent/10 text-accent"
                      : "border-surface-line text-content-secondary hover:bg-surface-raised hover:text-content",
                  )}
                >
                  {volume > 1 ? boostLabel : <Zap size={13} />}
                </button>
              )}
            >
              {[1, 2, 3, 4].map((factor) => (
                <DropdownMenuItem
                  key={factor}
                  icon={
                    Math.round(volume) === factor ? (
                      <Check size={13} />
                    ) : undefined
                  }
                  onSelect={() => applyVolume(factor)}
                >
                  {factor === 1 ? "100%" : t("tray.boostLevel", { factor })}
                </DropdownMenuItem>
              ))}
            </Popover>
          )}
        </div>
      )}

      {canRoute && outputDevices.length > 0 && (
        <Popover
          align="end"
          className="w-56 p-1"
          trigger={({ onClick, "aria-expanded": expanded }) => (
            <button
              type="button"
              onClick={onClick}
              aria-expanded={expanded}
              aria-label={t("tray.routeLabel", { name: channel.name })}
              className={cn(
                "no-drag mt-1 flex items-center gap-1 rounded text-[10px] text-content-muted transition-colors hover:text-accent motion-reduce:transition-none",
                focusRing,
              )}
            >
              <RouteIcon size={12} />
              {t("tray.route")}
            </button>
          )}
        >
          {outputDevices.map((device) => (
            <DropdownMenuItem key={device.id} onSelect={() => onRoute(device)}>
              <span className="truncate">{device.name}</span>
            </DropdownMenuItem>
          ))}
        </Popover>
      )}
    </div>
  );
}
