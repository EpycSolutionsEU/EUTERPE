/**
 * EuterpeSlider.
 *
 * A single slider used for volume, audio gain and every numerical setting. The
 * visual skin lives in `styles.css` (`.euterpe-slider`) so the browser default
 * appearance never leaks through. All state is controlled by the caller.
 */

import { cn } from "./core";

export interface EuterpeSliderProps {
  value: number;
  onChange: (next: number) => void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  /** Accessible name for the range input. */
  label: string;
  className?: string;
}

export function EuterpeSlider({
  value,
  onChange,
  min = 0,
  max = 1,
  step = 0.01,
  disabled = false,
  label,
  className,
}: EuterpeSliderProps) {
  return (
    <input
      type="range"
      role="slider"
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      onChange={(event) => onChange(Number(event.target.value))}
      className={cn("euterpe-slider no-drag w-full", className)}
    />
  );
}
