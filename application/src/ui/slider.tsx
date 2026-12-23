/**
 * EuterpeSlider.
 *
 * A single slider used for volume, audio gain and every numerical setting. The
 * visual skin lives in `styles.css` (`.euterpe-slider`) so the browser default
 * appearance never leaks through. All state is controlled by the caller.
 *
 * The skin follows the platform convention on macOS and iOS: a thin track whose
 * part left of the thumb is filled, plus a white round knob with a soft shadow.
 * The filled part is drawn as a CSS gradient, so the current position is handed
 * to the stylesheet as a percentage on every render.
 *
 * A change the user makes on the control itself is applied at once, so dragging
 * the knob stays one-to-one. A change that arrives from the outside — a volume
 * another writer just changed, seen through the live snapshot poll — glides to
 * its new position instead of jumping, so live updates read as movement. The
 * glide honours the persisted motion setting (the `data-motion` attribute the
 * app root sets) and the system's reduced-motion preference.
 */

import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
} from "react";

import { cn } from "./core";

/** How long an outside change takes to glide to its new position. */
const GLIDE_MS = 220;

/** Whether UI motion is switched on. Off is written by the app root. */
function motionEnabled(): boolean {
  return document.documentElement.dataset.motion !== "off";
}

/** Whether the operating system asks for reduced motion. */
function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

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
  // The position actually shown on the track. It follows `value` directly when
  // the user moves the control and eases towards it otherwise.
  const [shown, setShown] = useState(value);
  const shownRef = useRef(value);

  useEffect(() => {
    if (shownRef.current === value) return;

    // With motion off (or reduced motion asked for), snap straight to the value.
    if (!motionEnabled() || prefersReducedMotion()) {
      shownRef.current = value;
      setShown(value);
      return;
    }

    const from = shownRef.current;
    const target = value;
    const start = performance.now();
    let frame = requestAnimationFrame(function tick(now) {
      const progress = Math.min(1, (now - start) / GLIDE_MS);
      // Ease out cubic: quick departure, soft landing.
      const eased = 1 - Math.pow(1 - progress, 3);
      const raw = from + (target - from) * eased;
      // Snap to the step grid (keeps the value a valid fader position) and clamp
      // so rounding can never push it past the ends.
      const snapped = min + Math.round((raw - min) / step) * step;
      const next = Math.min(max, Math.max(min, snapped));
      shownRef.current = next;
      setShown(next);
      if (progress < 1) {
        frame = requestAnimationFrame(tick);
      } else {
        shownRef.current = target;
        setShown(target);
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [value, min, max, step]);

  const fraction = max === min ? 0 : Math.min(1, Math.max(0, (shown - min) / (max - min)));

  const handleChange = useCallback(
    (next: number) => {
      // A change made with the control is applied immediately, which also keeps
      // the glide above from running once the caller echoes the value back.
      shownRef.current = next;
      setShown(next);
      onChange(next);
    },
    [onChange],
  );

  return (
    <input
      type="range"
      role="slider"
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={shown}
      disabled={disabled}
      onChange={(event) => handleChange(Number(event.target.value))}
      style={{ "--euterpe-slider-fill": `${fraction * 100}%` } as CSSProperties}
      className={cn("euterpe-slider no-drag w-full", className)}
    />
  );
}
