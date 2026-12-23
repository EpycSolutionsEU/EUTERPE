/**
 * Level visualiser: a vertical stack of segments that fill from the bottom
 * with a live level.
 *
 * The lit segments walk a colour ramp from the quietest colour at the bottom to
 * the loudest at the top, and the ramp between the given stops is interpolated.
 * That produces a continuous green -> amber -> red progression instead of hard
 * colour blocks, and the whole ramp is configurable through `colors`.
 *
 * The fill is fractional rather than per-segment: the segment the level
 * currently reaches is lit only as far as the level has filled it, and every
 * change is eased by a short opacity transition. The bar therefore glides
 * between meter updates instead of snapping a whole segment at a time.
 *
 * A muted source keeps showing its level; it is drawn along a grey ramp instead
 * of the colour ramp, so the output stays readable while the muted state is
 * obvious at a glance.
 */

/**
 * Default ramp, matching the mixer's meter tokens (`--euterpe-meter-low/mid/high`
 * in `styles.css`): green at the floor, amber in the middle, red at the ceiling.
 */
const DEFAULT_COLORS = ["#2fbf7a", "#e6b23a", "#ef4d4d"];

/** Colour of a segment that is not lit. */
const INACTIVE_COLOR = "#484b4b";

/**
 * Grey ramp used while a source is muted: the same meter in grey steps from a
 * medium floor to a near-white ceiling, so the fill reads as a level without the
 * colour that signals an audible source. The floor sits well above the inactive
 * colour, so the quiet steps stay legible against the dark tray instead of
 * blending into the unlit segments.
 */
const MUTED_COLORS = ["#7b8494", "#b4bcc7", "#f7f9fb"];

interface AudioVisualizerProps {
  /** Level on a 0..100 scale. */
  level: number;
  muted?: boolean;
  segments?: number;
  /**
   * Colour ramp from the quietest segment (bottom) to the loudest (top). Any
   * number of `#rrggbb` stops; the transition between them is interpolated, so
   * the segments form a smooth ramp. Defaults to green -> amber -> red.
   */
  colors?: string[];
  className?: string;
}

/** Parse `#rgb` or `#rrggbb` into three 0..255 channels, or `null` if invalid. */
function parseHex(value: string): [number, number, number] | null {
  const match = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value.trim());
  if (!match) return null;

  const hex = match[1];
  const full =
    hex.length === 3
      ? hex
          .split("")
          .map((channel) => channel + channel)
          .join("")
      : hex;
  const int = Number.parseInt(full, 16);

  return [(int >> 16) & 0xff, (int >> 8) & 0xff, int & 0xff];
}

/**
 * Blend two colours; `t` runs 0..1 from `from` to `to`. A non-hex stop is kept
 * verbatim (its nearer neighbour), so the ramp still works if a caller passes
 * e.g. a CSS variable or a named colour.
 */
function mixHex(from: string, to: string, t: number): string {
  const a = parseHex(from);
  const b = parseHex(to);
  if (!a || !b) return t < 0.5 ? from : to;

  const mix = (index: number) => Math.round(a[index] + (b[index] - a[index]) * t);
  return `rgb(${mix(0)} ${mix(1)} ${mix(2)})`;
}

/** Colour at position `t` (0..1) along a multi-stop ramp. */
function rampColor(stops: string[], t: number): string {
  if (stops.length === 0) return DEFAULT_COLORS[0];
  if (stops.length === 1) return stops[0];

  const clamped = Math.min(1, Math.max(0, t));
  const scaled = clamped * (stops.length - 1);
  const index = Math.min(stops.length - 2, Math.floor(scaled));

  return mixHex(stops[index], stops[index + 1], scaled - index);
}

const AudioVisualizer: React.FC<AudioVisualizerProps> = ({
  level,
  muted = false,
  segments = 10,
  colors = DEFAULT_COLORS,
  className = "",
}) => {
  const normalizedLevel = Math.max(0, Math.min(100, level));

  // Fill measured in whole segments: 5.5 means five segments lit plus half of
  // the sixth. Keeping the fraction, instead of rounding it up to a whole
  // segment, is what lets the bar move continuously rather than in ten steps.
  // A muted source is not zeroed; it keeps showing its level along a grey ramp.
  const fill = (normalizedLevel / 100) * segments;

  // Muted sources use the grey ramp, so the level stays visible without the
  // colour that signals an audible source.
  const ramp = muted ? MUTED_COLORS : colors;

  // Position on the ramp, spread across the whole stack: the bottom segment is
  // the first stop, the top segment the last.
  const span = Math.max(1, segments - 1);

  return (
    <div
      className={`flex w-3 flex-col-reverse gap-px ${className}`}
      role="meter"
      aria-label={
        muted
          ? `Audio stummgeschaltet, Audiopegel ${normalizedLevel}%`
          : `Audiopegel ${normalizedLevel}%`
      }
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={normalizedLevel}
    >
      {Array.from({ length: segments }, (_, index) => {
        // How far the level has filled this segment: 0 = dark, 1 = fully lit.
        // The segment at the leading edge carries the fraction, so it brightens
        // smoothly as the level crosses it instead of popping on.
        const lit = Math.min(1, Math.max(0, fill - index));

        return (
          <div
            key={index}
            className="h-[1.5px] w-full overflow-hidden rounded-[1px]"
            style={{ backgroundColor: INACTIVE_COLOR }}
          >
            <div
              className="h-full w-full transition-[opacity,background-color] duration-300 ease-out"
              style={{
                backgroundColor: rampColor(ramp, index / span),
                opacity: lit,
              }}
            />
          </div>
        );
      })}
    </div>
  );
};

export default AudioVisualizer;
