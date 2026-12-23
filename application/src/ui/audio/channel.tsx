/**
 * AudioChannel: the full mixer channel strip — icon, name, status, meter,
 * gain, mute/solo, optional OS volume and collapsible technical details.
 */

import { ChevronDown } from "lucide-react";

import { EuterpeButton } from "../button";
import { EuterpeSlider } from "../slider";
import type { StatusTone } from "../status";
import { AudioMuteButton, AudioVolumeControl } from "./controls";
import { AudioLevelMeter, type MeterStatus } from "./meters";
import { AudioStatusIndicator } from "./status";

export interface AudioChannelProps {
  icon?: string | null;
  /** Text shown in the icon slot when no icon is available. */
  iconFallback: string;
  name: string;
  subtitle: string;
  statusTone: StatusTone;
  statusLabel: string;
  statusPulse?: boolean;
  rms: number;
  peak: number;
  meterStatus: MeterStatus;
  gainDb: number;
  onGainChange: (next: number) => void;
  canGain?: boolean;
  gainLabel: string;
  gainReadout: string;
  muted: boolean;
  canMute: boolean;
  onToggleMute: () => void;
  muteLabel: string;
  solo?: boolean;
  onToggleSolo?: () => void;
  soloLabel?: string;
  osVolume?: number | null;
  canVolume?: boolean;
  onVolumeChange?: (next: number) => void;
  volumeLabel?: string;
  volumeReadout?: string;
  /** Secondary technical rows shown only when the detail view is expanded. */
  detail?: Array<{ label: string; value: string }>;
  detailToggleLabel: string;
}

export function AudioChannel({
  icon,
  iconFallback,
  name,
  subtitle,
  statusTone,
  statusLabel,
  statusPulse,
  rms,
  peak,
  meterStatus,
  gainDb,
  onGainChange,
  canGain = true,
  gainLabel,
  gainReadout,
  muted,
  canMute,
  onToggleMute,
  muteLabel,
  solo,
  onToggleSolo,
  soloLabel,
  osVolume,
  canVolume = false,
  onVolumeChange,
  volumeLabel,
  volumeReadout,
  detail,
  detailToggleLabel,
}: AudioChannelProps) {
  const hasDetail = detail != null && detail.length > 0;
  return (
    <div className="flex flex-col gap-2.5 rounded-md border border-surface-line bg-surface-overlay p-3">
      <div className="flex items-start justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          {icon ? (
            <img src={icon} alt="" className="h-6 w-6 shrink-0 rounded" draggable={false} />
          ) : (
            <span className="grid h-6 w-6 shrink-0 place-items-center rounded bg-surface-raised text-[10px] font-semibold text-content-muted">
              {iconFallback}
            </span>
          )}
          <div className="min-w-0">
            <div className="truncate text-xs font-medium text-content" title={name}>
              {name}
            </div>
            <div className="mt-0.5 truncate text-[11px] text-content-muted">{subtitle}</div>
          </div>
        </div>
        <AudioStatusIndicator tone={statusTone} label={statusLabel} pulse={statusPulse} className="shrink-0" />
      </div>

      <AudioLevelMeter rms={rms} peak={peak} status={meterStatus} showReadout />

      <div className="flex items-center gap-2">
        <EuterpeSlider
          value={gainDb}
          onChange={onGainChange}
          min={-60}
          max={12}
          step={0.5}
          disabled={!canGain}
          label={gainLabel}
        />
        <span className="w-14 shrink-0 text-right font-mono text-[11px] text-content-secondary">
          {gainReadout}
        </span>
      </div>

      <div className="flex items-center gap-2">
        <AudioMuteButton
          muted={muted}
          disabled={!canMute}
          label={muteLabel}
          onToggle={onToggleMute}
          block
        />
        {onToggleSolo && soloLabel && (
          <EuterpeButton
            variant={solo ? "primary" : "secondary"}
            size="sm"
            aria-pressed={solo}
            onClick={onToggleSolo}
          >
            {soloLabel}
          </EuterpeButton>
        )}
      </div>

      {osVolume != null && onVolumeChange && volumeLabel && (
        <div className="flex items-center gap-2 border-t border-surface-line pt-2">
          <span className="w-14 shrink-0 text-[10px] uppercase tracking-wide text-content-muted">
            {volumeLabel}
          </span>
          <AudioVolumeControl
            value={osVolume}
            onChange={onVolumeChange}
            disabled={!canVolume}
            label={volumeLabel}
            readout={volumeReadout ?? ""}
          />
        </div>
      )}

      {hasDetail && (
        <details className="group border-t border-surface-line pt-2">
          <summary className="flex cursor-pointer list-none items-center gap-1 text-[11px] text-content-muted hover:text-content-secondary">
            <ChevronDown size={12} className="transition-transform group-open:rotate-180" />
            {detailToggleLabel}
          </summary>
          <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
            {detail.map((row) => (
              <div key={row.label} className="contents">
                <dt className="text-[11px] text-content-muted">{row.label}</dt>
                <dd className="truncate font-mono text-[11px] text-content-secondary" title={row.value}>
                  {row.value}
                </dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </div>
  );
}
