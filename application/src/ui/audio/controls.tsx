/**
 * Reusable audio controls: mute button and volume slider + readout row.
 */

import { Volume2, VolumeX } from "lucide-react";

import { EuterpeButton } from "../button";
import { cn } from "../core";
import { EuterpeSlider } from "../slider";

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
