/**
 * A read-only label/value row used across the account panels.
 */

import type { ReactNode } from "react";

export function InfoRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-surface-line py-2 last:border-b-0">
      <span className="text-xs text-content-secondary">{label}</span>
      <span className="text-xs text-content">{children}</span>
    </div>
  );
}
