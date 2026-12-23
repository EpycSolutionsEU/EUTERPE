/**
 * Device tab strip control for the tray mixer panel.
 */

import { cn, focusRing } from "../../ui";

export function DeviceTab({
  active,
  onClick,
  children,
}: {
  active: boolean;
  onClick: () => void;
  children: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={cn(
        "no-drag max-w-40 shrink-0 truncate rounded-full px-2.5 py-0.5 text-[11px] transition-colors",
        focusRing,
        "motion-reduce:transition-none",
        active
          ? "bg-accent text-white"
          : "text-content-secondary hover:bg-surface-overlay hover:text-content",
      )}
    >
      {children}
    </button>
  );
}
