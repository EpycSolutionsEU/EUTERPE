/**
 * AudioStatusIndicator: a compact status badge with a leading tone dot.
 */

import { cn } from "../core";
import { StatusBadge, type StatusTone } from "../status";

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
