/**
 * Navigation shell: AppTopbar, FloatingBottomNavigation and NavigationItem.
 *
 * Every navigation item has the exact same width, height, padding and icon
 * size, so the bar reads as one continuous element regardless of label length.
 */

import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

import { cn, focusRing } from "./core";

export interface NavigationItemProps {
  icon: LucideIcon;
  label: string;
  active: boolean;
  onSelect: () => void;
}

/** Fixed-geometry item: 80px wide, 48px tall, 18px icon, centred label. */
export function NavigationItem({ icon: Icon, label, active, onSelect }: NavigationItemProps) {
  return (
    <button
      type="button"
      onClick={onSelect}
      aria-current={active ? "page" : undefined}
      title={label}
      className={cn(
        "no-drag flex h-12 w-20 shrink-0 flex-col items-center justify-center gap-1 rounded-xl text-[10px] font-medium leading-none transition-colors",
        focusRing,
        "motion-reduce:transition-none",
        active
          ? "bg-accent/15 text-accent"
          : "text-content-secondary hover:bg-surface-overlay hover:text-content",
      )}
    >
      <Icon size={18} className="shrink-0" aria-hidden="true" />
      <span className="w-full truncate px-1 text-center">{label}</span>
    </button>
  );
}

export function FloatingBottomNavigation({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <nav
      aria-label={label}
      className="pointer-events-none fixed inset-x-0 bottom-0 z-30 flex justify-center px-3 pb-4"
    >
      <div className="pointer-events-auto flex max-w-full items-center gap-1 overflow-x-auto rounded-2xl border border-surface-line/80 bg-surface-raised/85 p-1.5 shadow-2xl backdrop-blur-xl">
        {children}
      </div>
    </nav>
  );
}

/** Custom window topbar; acts as the Tauri drag region. */
export function AppTopbar({
  brand,
  actions,
  className,
}: {
  brand: ReactNode;
  actions: ReactNode;
  className?: string;
}) {
  return (
    <header
      data-tauri-drag-region
      className={cn(
        "flex items-center justify-between gap-2 border-b border-surface-line bg-surface-raised px-3 py-2.5",
        className,
      )}
    >
      <div data-tauri-drag-region className="flex min-w-0 items-center gap-3">
        {brand}
      </div>
      <div className="flex shrink-0 items-center gap-3 text-[11px] text-content-secondary sm:gap-4">
        {actions}
      </div>
    </header>
  );
}
