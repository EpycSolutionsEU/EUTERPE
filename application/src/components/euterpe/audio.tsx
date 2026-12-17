/**
 * Audio components: AudioLevelMeter, AudioPeakMeter, AudioChannel,
 * AudioDeviceSelector, AudioSourceSelector, AudioVolumeControl,
 * AudioMuteButton and AudioStatusIndicator.
 *
 * The meters are pure presentational components. They receive already
 * aggregated `rms`/`peak` amplitudes through props and never open an audio
 * stream, poll the backend or synthesise a level of their own.
 */

import { ChevronDown, Volume2, VolumeX } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { EuterpeButton, EuterpeIconButton } from "./button";
import { cn } from "./core";
import { EuterpeSelect, type SelectOption } from "./select";
import { EuterpeSlider } from "./slider";
import { StatusBadge } from "./status";
import type { StatusTone } from "./status";

/* --- Level maths --------------------------------------------------------- */

const MIN_AMP = 1e-5;

/** Convert a linear amplitude to dBFS, floored so silence never yields -Infinity. */
export function amplitudeToDb(amplitude: number): number {
  return 20 * Math.log10(Math.max(amplitude, MIN_AMP));
}

/** Map an amplitude onto 0..1 across the meter's dB window. */
export function meterFraction(amplitude: number, floorDb = -60, ceilDb = 0): number {
  const fraction = (amplitudeToDb(amplitude) - floorDb) / (ceilDb - floorDb);
  return Math.min(1, Math.max(0, fraction));
}

/** Format a peak amplitude as a dBFS readout (`-∞` at the noise floor). */
export function formatDb(amplitude: number, floorDb = -60): string {
  if (amplitude <= 0) return "-∞";
  const db = amplitudeToDb(amplitude);
  if (db <= floorDb) return "-∞";
  return `${db > 0 ? "+" : ""}${db.toFixed(1)}`;
}

/**
 * Metering state of a source. The meter stays empty for every state other than
 * `active`/`idle`; the reason is shown by `AudioStatusIndicator`, never inside
 * the level area.
 */
export type MeterStatus =
  | "active"
  | "idle"
  | "unsupported"
  | "no_permission"
  | "unavailable"
  | "error";

const MEASURABLE: ReadonlySet<MeterStatus> = new Set(["active", "idle"]);

/** Zone boundaries in dBFS: green below -12, amber to -3, red above. */
const ZONE_MID_DB = -12;
const ZONE_HIGH_DB = -3;

/* --- AudioLevelMeter ----------------------------------------------------- */

export interface AudioLevelMeterProps {
  /** RMS amplitude 0..1. */
  rms: number;
  /** Peak amplitude 0..1. */
  peak: number;
  status?: MeterStatus;
  /** dB window floor (default -60). */
  floorDb?: number;
  /** dB window ceiling (default 0). */
  ceilDb?: number;
  /** Render the dB scale beneath the bar. */
  showScale?: boolean;
  /** Render the numeric peak readout to the right of the bar. */
  showReadout?: boolean;
  className?: string;
}

export function AudioLevelMeter({
  rms,
  peak,
  status = "active",
  floorDb = -60,
  ceilDb = 0,
  showScale = true,
  showReadout = false,
  className,
}: AudioLevelMeterProps) {
  const measurable = MEASURABLE.has(status);
  const rmsFraction = measurable ? meterFraction(rms, floorDb, ceilDb) : 0;
  const peakFraction = measurable ? meterFraction(peak, floorDb, ceilDb) : 0;

  // Peak-hold: rise instantly, then decay slowly after a short hold.
  const heldRef = useRef(0);
  const heldAtRef = useRef(0);
  const [held, setHeld] = useState(0);

  useEffect(() => {
    if (!measurable) {
      heldRef.current = 0;
      setHeld(0);
      return;
    }
    if (peakFraction >= heldRef.current) {
      heldRef.current = peakFraction;
      heldAtRef.current = Date.now();
      setHeld(peakFraction);
    }
  }, [peakFraction, measurable]);

  useEffect(() => {
    const id = window.setInterval(() => {
      if (heldRef.current <= 0) return;
      if (Date.now() - heldAtRef.current < 900) return;
      const next = Math.max(rmsFraction, heldRef.current - 0.025);
      if (next !== heldRef.current) {
        heldRef.current = next;
        setHeld(next);
      }
    }, 60);
    return () => window.clearInterval(id);
  }, [rmsFraction]);

  const midPct = meterFraction(Math.pow(10, ZONE_MID_DB / 20), floorDb, ceilDb) * 100;
  const highPct = meterFraction(Math.pow(10, ZONE_HIGH_DB / 20), floorDb, ceilDb) * 100;
  const gradient = `linear-gradient(to right, var(--euterpe-meter-low) 0, var(--euterpe-meter-low) ${midPct}%, var(--euterpe-meter-mid) ${midPct}%, var(--euterpe-meter-mid) ${highPct}%, var(--euterpe-meter-high) ${highPct}%, var(--euterpe-meter-high) 100%)`;

  const idle = status === "idle";
  const peakTone = peakFraction >= highPct / 100 ? "bg-meter-high" : peakFraction >= midPct / 100 ? "bg-meter-mid" : "bg-meter-low";

  return (
    <div className={cn("flex flex-col gap-1", className)}>
      <div className="flex items-center gap-2">
        <div
          className={cn(
            "relative h-2.5 flex-1 overflow-hidden rounded-sm border border-surface-line bg-surface-overlay",
            idle && "opacity-70",
          )}
        >
          {/* Faint zone shading so the scale is readable even when silent. */}
          <div className="absolute inset-0 opacity-15" style={{ background: gradient }} aria-hidden="true" />
          {/* RMS fill, clipped to the current level. */}
          <div
            className="absolute inset-y-0 left-0 w-full"
            style={{
              background: gradient,
              clipPath: `inset(0 ${100 - rmsFraction * 100}% 0 0)`,
              transition: "clip-path 90ms linear",
            }}
            aria-hidden="true"
          />
          {/* Peak-hold marker. */}
          {measurable && held > 0 && (
            <div
              className={cn("absolute inset-y-0 w-0.5", peakTone)}
              style={{ left: `calc(${held * 100}% - 1px)` }}
              aria-hidden="true"
            />
          )}
        </div>
        {showReadout && (
          <span className="w-11 shrink-0 text-right font-mono text-[11px] text-content-secondary">
            {measurable ? formatDb(peak, floorDb) : "—"}
          </span>
        )}
      </div>

      {showScale && <MeterScale floorDb={floorDb} ceilDb={ceilDb} />}
    </div>
  );
}

/** dB tick marks and labels shown under a meter. */
function MeterScale({ floorDb, ceilDb }: { floorDb: number; ceilDb: number }) {
  const ticks: number[] = [];
  for (let db = 0; db >= floorDb; db -= 6) ticks.push(db);
  const labels = [-60, -36, -12, 0].filter((db) => db >= floorDb && db <= ceilDb);

  return (
    <div className="relative h-2.5 select-none" aria-hidden="true">
      {ticks.map((db) => (
        <span
          key={db}
          className="absolute top-0 h-1 w-px bg-surface-line"
          style={{ left: `${meterFraction(Math.pow(10, db / 20), floorDb, ceilDb) * 100}%` }}
        />
      ))}
      {labels.map((db) => {
        const pos = meterFraction(Math.pow(10, db / 20), floorDb, ceilDb) * 100;
        return (
          <span
            key={db}
            className="absolute top-1 font-mono text-[9px] leading-none text-content-muted"
            style={{
              left: `${pos}%`,
              transform: `translateX(${-pos}%)`,
            }}
          >
            {db}
          </span>
        );
      })}
    </div>
  );
}

/* --- AudioPeakMeter ------------------------------------------------------ */

export interface AudioPeakMeterProps {
  peak: number;
  status?: MeterStatus;
  floorDb?: number;
  ceilDb?: number;
  className?: string;
}

/** Slim peak-only meter for compact rows (no RMS fill, no scale). */
export function AudioPeakMeter({ peak, status = "active", floorDb = -60, ceilDb = 0, className }: AudioPeakMeterProps) {
  const measurable = MEASURABLE.has(status);
  const fraction = measurable ? meterFraction(peak, floorDb, ceilDb) : 0;
  const midPct = meterFraction(Math.pow(10, ZONE_MID_DB / 20), floorDb, ceilDb) * 100;
  const highPct = meterFraction(Math.pow(10, ZONE_HIGH_DB / 20), floorDb, ceilDb) * 100;
  return (
    <div
      className={cn(
        "relative h-1.5 w-full overflow-hidden rounded-full border border-surface-line bg-surface-overlay",
        className,
      )}
    >
      <div
        className="absolute inset-y-0 left-0 w-full"
        style={{
          background: `linear-gradient(to right, var(--euterpe-meter-low) 0, var(--euterpe-meter-low) ${midPct}%, var(--euterpe-meter-mid) ${midPct}%, var(--euterpe-meter-mid) ${highPct}%, var(--euterpe-meter-high) ${highPct}%, var(--euterpe-meter-high) 100%)`,
          clipPath: `inset(0 ${100 - fraction * 100}% 0 0)`,
          transition: "clip-path 90ms linear",
        }}
        aria-hidden="true"
      />
    </div>
  );
}

/* --- AudioStatusIndicator ------------------------------------------------ */

export interface AudioStatusIndicatorProps {
  tone: StatusTone;
  label: string;
  pulse?: boolean;
  className?: string;
}

export function AudioStatusIndicator({ tone, label, pulse = false, className }: AudioStatusIndicatorProps) {
  return (
    <StatusBadge tone={tone} dot={false} className={className}>
      <span className={cn("h-1.5 w-1.5 rounded-full", pulse && "animate-pulse")} aria-hidden="true" />
      {label}
    </StatusBadge>
  );
}

/* --- AudioMuteButton ----------------------------------------------------- */

export function AudioMuteButton({
  muted,
  disabled = false,
  label,
  onToggle,
  block = false,
}: {
  muted: boolean;
  disabled?: boolean;
  label: string;
  onToggle: () => void;
  block?: boolean;
}) {
  return (
    <EuterpeButton
      variant={muted ? "destructive" : "secondary"}
      size="sm"
      block={block}
      disabled={disabled}
      aria-pressed={muted}
      onClick={onToggle}
      icon={muted ? <VolumeX size={13} /> : <Volume2 size={13} />}
    >
      {label}
    </EuterpeButton>
  );
}

/* --- AudioVolumeControl -------------------------------------------------- */

export interface AudioVolumeControlProps {
  value: number;
  onChange: (next: number) => void;
  disabled?: boolean;
  /** Accessible name for the slider. */
  label: string;
  /** Formatted readout shown next to the slider. */
  readout: string;
  className?: string;
}

/** Slider + percentage readout on one row; used for OS and app volumes. */
export function AudioVolumeControl({
  value,
  onChange,
  disabled = false,
  label,
  readout,
  className,
}: AudioVolumeControlProps) {
  return (
    <div className={cn("flex items-center gap-2", className)}>
      <EuterpeSlider
        value={value}
        onChange={onChange}
        min={0}
        max={1}
        step={0.01}
        disabled={disabled}
        label={label}
      />
      <span className="w-11 shrink-0 text-right font-mono text-[11px] text-content-secondary">
        {readout}
      </span>
    </div>
  );
}

/* --- AudioChannel -------------------------------------------------------- */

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

/* --- Selectors ----------------------------------------------------------- */

export interface AudioDeviceSelectorProps {
  /** Accessible name for the selector. */
  label: string;
  devices: ReadonlyArray<{ id: string; name: string; is_default: boolean; is_virtual: boolean }>;
  value: string | null;
  onChange: (id: string) => void;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}

/** Device picker; annotates the system default and virtual devices. */
export function AudioDeviceSelector({
  label,
  devices,
  value,
  onChange,
  placeholder,
  disabled = false,
  className,
}: AudioDeviceSelectorProps) {
  const options: SelectOption[] = devices.map((device) => ({
    value: device.id,
    label: device.name,
    description: [
      device.is_default ? "system default" : null,
      device.is_virtual ? "virtual" : null,
    ]
      .filter(Boolean)
      .join(" · ") || undefined,
  }));
  return (
    <EuterpeSelect
      label={label}
      value={value}
      options={options}
      onChange={onChange}
      placeholder={placeholder}
      disabled={disabled}
      className={className}
    />
  );
}

export interface AudioSourceSelectorProps {
  label: string;
  sources: ReadonlyArray<{ id: string; name: string; description?: string }>;
  value: string | null;
  onChange: (id: string) => void;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}

/** Generic source picker for the mixer's secondary controls. */
export function AudioSourceSelector({
  label,
  sources,
  value,
  onChange,
  placeholder,
  disabled = false,
  className,
}: AudioSourceSelectorProps) {
  return (
    <EuterpeSelect
      label={label}
      value={value}
      options={sources.map((source) => ({
        value: source.id,
        label: source.name,
        description: source.description,
      }))}
      onChange={onChange}
      placeholder={placeholder}
      disabled={disabled}
      className={className}
    />
  );
}

/** Small helper so callers can render an icon-only overflow control. */
export function AudioOverflowButton({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <EuterpeIconButton label={label} size="sm" onClick={onClick}>
      {children}
    </EuterpeIconButton>
  );
}
