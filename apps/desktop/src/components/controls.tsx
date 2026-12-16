/**
 * Legacy input controls.
 *
 * Kept as thin adapters over the EUTERPE design system so existing screens keep
 * working; all of them now render the central `EuterpeSlider`, which means one
 * track height, thumb size and interaction model across the whole app.
 *
 * New code should import `EuterpeSlider` / `AudioVolumeControl` from
 * `components/euterpe` directly.
 */

import { formatPercent } from "../lib/format";
import { EuterpeSlider } from "./euterpe";

/** Horizontal slider for a linear 0..1 volume. */
export function VolumeSlider({
  value,
  onChange,
  disabled = false,
  min = 0,
  max = 1,
}: {
  value: number;
  onChange: (next: number) => void;
  disabled?: boolean;
  min?: number;
  max?: number;
}) {
  return (
    <EuterpeSlider
      value={value}
      onChange={onChange}
      disabled={disabled}
      min={min}
      max={max}
      step={0.01}
      label="Volume"
    />
  );
}

/** Slider for a mixer gain expressed in dB, with a dB readout. */
export function GainFader({
  value,
  onChange,
  disabled = false,
  min = -60,
  max = 12,
}: {
  value: number;
  onChange: (next: number) => void;
  disabled?: boolean;
  min?: number;
  max?: number;
}) {
  return (
    <div className="flex items-center gap-2">
      <EuterpeSlider
        value={value}
        onChange={onChange}
        disabled={disabled}
        min={min}
        max={max}
        step={0.5}
        label="Gain"
      />
      <span className="w-16 shrink-0 text-right font-mono text-[11px] text-content-secondary">
        {value <= min ? "-∞ dB" : `${value > 0 ? "+" : ""}${value.toFixed(1)} dB`}
      </span>
    </div>
  );
}

/** A labelled volume row combining a slider with a percentage readout. */
export function VolumeRow({
  label,
  value,
  onChange,
  disabled = false,
}: {
  label: string;
  value: number | null;
  onChange: (next: number) => void;
  disabled?: boolean;
}) {
  return (
    <div className="flex items-center gap-3">
      <span className="w-24 shrink-0 truncate text-xs text-content-secondary">{label}</span>
      <VolumeSlider value={value ?? 0} onChange={onChange} disabled={disabled || value == null} />
      <span className="w-12 shrink-0 text-right font-mono text-[11px] text-content-secondary">
        {value == null ? "n/a" : formatPercent(value)}
      </span>
    </div>
  );
}
