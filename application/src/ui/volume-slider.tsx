/**
 * Volume slider adapter.
 *
 * A thin, screen-friendly wrapper over the EUTERPE design system so existing
 * screens keep a single track height, thumb size and interaction model.
 *
 * New code should import `EuterpeSlider` / `AudioVolumeControl` from the design
 * system entry point (`./index`) directly.
 */

import { EuterpeSlider } from "./index";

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
