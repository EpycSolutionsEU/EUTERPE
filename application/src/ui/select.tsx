/**
 * EuterpeSelect / EuterpeDropdown.
 *
 * Every value picker and menu in the app goes through these two components, so
 * the native browser rendering never shows up inside EUTERPE. Both are fully
 * keyboard operable (Arrow keys, Home/End, Enter, Escape) and close on an
 * outside click.
 */

import { Check, ChevronDown } from "lucide-react";
import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";

import { cn, focusRing } from "./core";

export interface SelectOption {
  value: string;
  label: string;
  description?: string;
  disabled?: boolean;
}

export interface EuterpeSelectProps {
  value: string | null;
  options: ReadonlyArray<SelectOption>;
  onChange: (value: string) => void;
  /** Text shown when nothing is selected. */
  placeholder?: string;
  disabled?: boolean;
  /** Accessible name for the control. */
  label: string;
  size?: "sm" | "md";
  className?: string;
}

const SELECT_SIZE: Record<"sm" | "md", string> = {
  sm: "h-7 text-xs",
  md: "h-9 text-sm",
};

export function EuterpeSelect({
  value,
  options,
  onChange,
  placeholder = "—",
  disabled = false,
  label,
  size = "md",
  className,
}: EuterpeSelectProps) {
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  const selected = options.find((option) => option.value === value) ?? null;

  // Re-anchor the keyboard cursor on the selected row each time the menu opens.
  useEffect(() => {
    if (!open) return;
    const index = options.findIndex((option) => option.value === value);
    setActiveIndex(index >= 0 ? index : 0);
  }, [open, options, value]);

  useEffect(() => {
    if (!open) return undefined;
    const onDocDown = (event: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDocDown);
    return () => document.removeEventListener("mousedown", onDocDown);
  }, [open]);

  const commit = useCallback(
    (index: number) => {
      const option = options[index];
      if (!option || option.disabled) return;
      onChange(option.value);
      setOpen(false);
    },
    [options, onChange],
  );

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (disabled) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (open) commit(activeIndex);
      else setOpen(true);
      return;
    }
    if (!open) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setOpen(true);
      }
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((index) => Math.min(options.length - 1, index + 1));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((index) => Math.max(0, index - 1));
    } else if (event.key === "Home") {
      event.preventDefault();
      setActiveIndex(0);
    } else if (event.key === "End") {
      event.preventDefault();
      setActiveIndex(options.length - 1);
    }
  };

  return (
    <div ref={rootRef} className={cn("relative", className)}>
      <button
        type="button"
        role="combobox"
        aria-expanded={open}
        aria-haspopup="listbox"
        aria-controls={open ? listId : undefined}
        aria-label={label}
        disabled={disabled}
        onClick={() => setOpen((prev) => !prev)}
        onKeyDown={onKeyDown}
        className={cn(
          "no-drag flex w-full items-center justify-between gap-2 rounded-md border border-surface-line bg-surface-overlay px-2.5 text-content transition-colors hover:bg-surface-raised",
          focusRing,
          "disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none",
          SELECT_SIZE[size],
        )}
      >
        <span className={cn("truncate text-left", !selected && "text-content-muted")}>
          {selected ? selected.label : placeholder}
        </span>
        <ChevronDown
          size={14}
          className={cn("shrink-0 text-content-muted transition-transform", open && "rotate-180")}
        />
      </button>
      {open && (
        <ul
          id={listId}
          role="listbox"
          aria-label={label}
          className="absolute z-50 mt-1 max-h-64 w-full overflow-y-auto rounded-md border border-surface-line bg-surface-raised p-1 shadow-2xl"
        >
          {options.map((option, index) => {
            const isSelected = option.value === value;
            const isActive = index === activeIndex;
            return (
              <li
                key={option.value}
                role="option"
                aria-selected={isSelected}
                aria-disabled={option.disabled || undefined}
                onMouseEnter={() => setActiveIndex(index)}
                onClick={() => commit(index)}
                className={cn(
                  "flex cursor-pointer items-center justify-between gap-2 rounded px-2 py-1.5 text-xs",
                  isActive ? "bg-accent/15 text-content" : "text-content-secondary",
                  option.disabled && "cursor-not-allowed opacity-40",
                )}
              >
                <span className="min-w-0">
                  <span className="block truncate">{option.label}</span>
                  {option.description && (
                    <span className="block truncate text-[11px] text-content-muted">
                      {option.description}
                    </span>
                  )}
                </span>
                {isSelected && <Check size={13} className="shrink-0 text-accent" />}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

export interface DropdownTriggerProps {
  onClick: () => void;
  "aria-expanded": boolean;
  "aria-haspopup": "menu";
}

export interface EuterpeDropdownProps {
  /** Render prop so the trigger keeps control of its own click behaviour. */
  trigger: (props: DropdownTriggerProps) => ReactNode;
  children: ReactNode;
  align?: "start" | "end";
  className?: string;
}

export function EuterpeDropdown({
  trigger,
  children,
  align = "end",
  className,
}: EuterpeDropdownProps) {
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
      {trigger({
        onClick: () => setOpen((prev) => !prev),
        "aria-expanded": open,
        "aria-haspopup": "menu",
      })}
      {open && (
        <div
          role="menu"
          onClick={() => setOpen(false)}
          className={cn(
            "absolute z-50 mt-1 min-w-44 rounded-md border border-surface-line bg-surface-raised p-1 shadow-2xl",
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
