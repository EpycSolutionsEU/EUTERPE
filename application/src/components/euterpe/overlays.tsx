/**
 * Feedback overlays: Tooltip, Popover, DropdownMenu, Dialog and Toast.
 *
 * These are the only components allowed to render floating surfaces, so every
 * popup in the app shares the same elevation, border, radius and focus rules.
 */

import { X } from "lucide-react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";

import { EuterpeIconButton } from "./button";
import { cn, focusRing } from "./core";
import type { StatusTone } from "./status";

const SURFACE =
  "rounded-md border border-surface-line bg-surface-raised shadow-2xl";

/* --- Tooltip ------------------------------------------------------------- */

export interface TooltipProps {
  label: string;
  children: ReactNode;
  side?: "top" | "bottom";
}

export function Tooltip({ label, children, side = "top" }: TooltipProps) {
  return (
    <span className="group relative inline-flex">
      {children}
      <span
        role="tooltip"
        className={cn(
          "pointer-events-none absolute left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded border border-surface-line bg-surface-overlay px-2 py-1 text-[11px] text-content opacity-0 shadow-lg transition-opacity group-hover:opacity-100 group-focus-within:opacity-100 motion-reduce:transition-none",
          side === "top" ? "bottom-full mb-1.5" : "top-full mt-1.5",
        )}
      >
        {label}
      </span>
    </span>
  );
}

/* --- Popover ------------------------------------------------------------- */

export interface PopoverProps {
  trigger: (props: { onClick: () => void; "aria-expanded": boolean }) => ReactNode;
  children: ReactNode;
  align?: "start" | "end";
  className?: string;
}

export function Popover({ trigger, children, align = "end", className }: PopoverProps) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return undefined;
    const onDocDown = (event: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDocDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={rootRef} className="relative">
      {trigger({ onClick: () => setOpen((prev) => !prev), "aria-expanded": open })}
      {open && (
        <div
          className={cn(
            "absolute z-50 mt-1",
            SURFACE,
            align === "end" ? "right-0" : "left-0",
            className,
          )}
        >
          {children}
        </div>
      )}
    </div>
  );
}

/* --- DropdownMenu -------------------------------------------------------- */

export interface DropdownMenuItemProps {
  onSelect?: () => void;
  icon?: ReactNode;
  children: ReactNode;
  disabled?: boolean;
  destructive?: boolean;
}

export function DropdownMenuItem({
  onSelect,
  icon,
  children,
  disabled = false,
  destructive = false,
}: DropdownMenuItemProps) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={onSelect}
      className={cn(
        "flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none",
        focusRing,
        destructive
          ? "text-signal-bad hover:bg-signal-bad/10"
          : "text-content-secondary hover:bg-surface-overlay hover:text-content",
      )}
    >
      {icon}
      {children}
    </button>
  );
}

/* --- Dialog -------------------------------------------------------------- */

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children?: ReactNode;
  footer?: ReactNode;
  /** Tailwind max-width class for the panel. */
  width?: string;
}

export function Dialog({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  width = "max-w-lg",
}: DialogProps) {
  const panelRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return undefined;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    panelRef.current?.focus();
    return () => document.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center p-4">
      <div
        className="absolute inset-0 bg-black/60 backdrop-blur-sm"
        onClick={onClose}
        aria-hidden="true"
      />
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className={cn(
          "relative z-10 w-full overflow-hidden rounded-lg border border-surface-line bg-surface-raised shadow-2xl focus:outline-none",
          width,
        )}
      >
        <header className="flex items-start justify-between gap-3 border-b border-surface-line px-4 py-3">
          <div>
            <h2 className="text-sm font-semibold text-content">{title}</h2>
            {description && <p className="mt-0.5 text-xs text-content-muted">{description}</p>}
          </div>
          <EuterpeIconButton label="close" size="sm" onClick={onClose}>
            <X size={15} />
          </EuterpeIconButton>
        </header>
        {children && <div className="px-4 py-4 text-sm text-content-secondary">{children}</div>}
        {footer && (
          <footer className="flex justify-end gap-2 border-t border-surface-line px-4 py-3">
            {footer}
          </footer>
        )}
      </div>
    </div>
  );
}

/* --- Toast --------------------------------------------------------------- */

export interface ToastMessage {
  id: number;
  message: string;
  tone: StatusTone;
}

interface ToastValue {
  show: (message: string, tone?: StatusTone) => void;
}

const ToastContext = createContext<ToastValue | null>(null);

const TOAST_TONE: Record<StatusTone, string> = {
  neutral: "border-surface-line bg-surface-raised text-content",
  accent: "border-accent/40 bg-surface-raised text-content",
  good: "border-signal-good/40 bg-surface-raised text-content",
  warn: "border-signal-warn/40 bg-surface-raised text-content",
  bad: "border-signal-bad/40 bg-surface-raised text-content",
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const counter = useRef(0);

  const show = useCallback((message: string, tone: StatusTone = "neutral") => {
    const id = counter.current++;
    setToasts((prev) => [...prev, { id, message, tone }]);
    window.setTimeout(() => setToasts((prev) => prev.filter((toast) => toast.id !== id)), 4000);
  }, []);

  const value = useMemo<ToastValue>(() => ({ show }), [show]);

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div
        aria-live="polite"
        className="pointer-events-none fixed inset-x-0 bottom-24 z-[70] flex flex-col items-center gap-2 px-4"
      >
        {toasts.map((toast) => (
          <div
            key={toast.id}
            className={cn(
              "pointer-events-auto max-w-md rounded-md border px-3 py-2 text-xs shadow-2xl",
              TOAST_TONE[toast.tone],
            )}
          >
            {toast.message}
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}

/** Show a transient toast. Must be used inside a `ToastProvider`. */
export function useToast(): ToastValue {
  const value = useContext(ToastContext);
  if (!value) throw new Error("useToast must be used within a ToastProvider");
  return value;
}
