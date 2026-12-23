/**
 * Navigation shell: AppTopbar, FloatingBottomNavigation and NavigationItem.
 *
 * Navigation is driven by react-router: every item is a `NavLink`, so the
 * active entry follows the current route on its own and carries
 * `aria-current="page"`. Every navigation item has the exact same width,
 * height, padding and icon size, so the bar reads as one continuous element
 * regardless of label length.
 */

import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { NavLink } from "react-router";

import { cn, focusRing } from "./core";

export interface NavigationItemProps {
  /** Route path this entry navigates to. */
  to: string;
  icon: LucideIcon;
  label: string;
}

/**
 * Fixed-geometry item: 80px wide, 48px tall, 18px icon, centred label.
 *
 * Rendered as a react-router `NavLink`, which marks itself active for the
 * matching route and sets `aria-current="page"` accordingly.
 */
export function NavigationItem({ to, icon: Icon, label }: NavigationItemProps) {
  return (
    <NavLink
      to={to}
      title={label}
      className={({ isActive }) =>
        cn(
          "no-drag flex h-12 w-20 shrink-0 flex-col items-center justify-center gap-1 rounded-xl text-[10px] font-medium leading-none transition-colors",
          focusRing,
          "motion-reduce:transition-none",
          isActive
            ? "bg-accent/15 text-accent"
            : "text-content-secondary hover:bg-surface-overlay hover:text-content",
        )
      }
    >
      <Icon size={18} className="shrink-0" aria-hidden="true" />
      <span className="w-full truncate px-1 text-center">{label}</span>
    </NavLink>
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

/**
 * Custom window topbar.
 *
 * The whole bar is a Tauri drag region (`deep`), so the window can be moved by
 * grabbing anywhere on it, including the brand text. Buttons, inputs and other
 * interactive elements still block dragging and stay clickable, because the
 * drag-region script treats those tags as non-draggable.
 */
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
      data-tauri-drag-region="deep"
      className={cn(
        "flex items-center justify-between gap-2 border-b border-surface-line bg-surface-raised px-3 py-2.5",
        className,
      )}
    >
      <div className="flex min-w-0 items-center gap-3">
        {brand}
      </div>
      <div className="flex shrink-0 items-center gap-3 text-[11px] text-content-secondary sm:gap-4">
        {actions}
      </div>
    </header>
  );
}
