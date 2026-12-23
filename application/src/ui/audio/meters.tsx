/**
 * Level meters and their level maths.
 *
 * The meters are pure presentational components. They receive already
 * aggregated `rms`/`peak` amplitudes through props and never open an audio
 * stream, poll the backend or synthesise a level of their own.
 */

import { useEffect, useRef, useState } from "react";

import { cn } from "../core";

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
