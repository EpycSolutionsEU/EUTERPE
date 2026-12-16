/**
 * StatusBadge and ProgressIndicator.
 *
 * Small feedback primitives shared by every view. Status colours stay
 * semantic (good / warn / bad); the brand identity is carried by the accent
 * tokens, never by green.
 */

import type { ReactNode } from "react";

import { cn } from "./core";

export type StatusTone = "neutral" | "accent" | "good" | "warn" | "bad";

const BADGE_TONE: Record<StatusTone, string> = {
  neutral: "border-surface-line bg-surface-overlay text-content-secondary",
  accent: "border-accent/40 bg-accent/10 text-accent",
  good: "border-signal-good/40 bg-signal-good/10 text-signal-good",
  warn: "border-signal-warn/40 bg-signal-warn/10 text-signal-warn",
  bad: "border-signal-bad/40 bg-signal-bad/10 text-signal-bad",
};

const DOT_TONE: Record<StatusTone, string> = {
  neutral: "bg-content-muted",
  accent: "bg-accent",
  good: "bg-signal-good",
  warn: "bg-signal-warn",
  bad: "bg-signal-bad",
};

export interface StatusBadgeProps {
  tone?: StatusTone;
  children: ReactNode;
  /** Show a leading status dot. */
  dot?: boolean;
  className?: string;
}

export function StatusBadge({ tone = "neutral", children, dot = false, className }: StatusBadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium",
        BADGE_TONE[tone],
        className,
      )}
    >
      {dot && <span className={cn("h-1.5 w-1.5 rounded-full", DOT_TONE[tone])} />}
      {children}
    </span>
  );
}

/** Inline error note used under failed loads and actions. */
export function ErrorNote({ message }: { message: string }) {
  return (
    <div
      role="alert"
      className="rounded-md border border-signal-bad/40 bg-signal-bad/10 px-3 py-2 text-xs text-signal-bad"
    >
      {message}
    </div>
  );
}

export interface ProgressIndicatorProps {
  /** 0..1 progress; omit for an indeterminate bar. */
  value?: number;
  tone?: StatusTone;
  className?: string;
}

export function ProgressIndicator({ value, tone = "accent", className }: ProgressIndicatorProps) {
  const indeterminate = value == null;
  const clamped = indeterminate ? 0 : Math.min(1, Math.max(0, value));
  return (
    <div
      role="progressbar"
      aria-valuemin={indeterminate ? undefined : 0}
      aria-valuemax={indeterminate ? undefined : 100}
      aria-valuenow={indeterminate ? undefined : Math.round(clamped * 100)}
      className={cn("h-1.5 w-full overflow-hidden rounded-full bg-surface-line", className)}
    >
      <div
        className={cn(
          "h-full rounded-full transition-[width] duration-200 motion-reduce:transition-none",
          DOT_TONE[tone],
          indeterminate && "w-1/3 animate-pulse",
        )}
        style={indeterminate ? undefined : { width: `${clamped * 100}%` }}
      />
    </div>
  );
}
