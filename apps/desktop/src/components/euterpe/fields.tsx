/**
 * EuterpeInput, EuterpeTextarea, EuterpeCheckbox, EuterpeSwitch, EuterpeRadioGroup.
 *
 * The remaining form primitives of the design system. Each is fully controlled
 * and only reports through `onChange`; none of them persists state itself.
 */

import { Check } from "lucide-react";
import { forwardRef, type InputHTMLAttributes, type TextareaHTMLAttributes } from "react";

import { cn, focusRing } from "./core";

const FIELD =
  "no-drag w-full rounded-md border border-surface-line bg-surface-overlay px-2.5 py-1.5 text-sm text-content placeholder:text-content-muted focus:border-accent/60 focus:outline-none focus:ring-2 focus:ring-accent/30 disabled:cursor-not-allowed disabled:opacity-50";

export const EuterpeInput = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(
  function EuterpeInput({ className, ...rest }, ref) {
    return <input ref={ref} className={cn(FIELD, className)} {...rest} />;
  },
);

export const EuterpeTextarea = forwardRef<
  HTMLTextAreaElement,
  TextareaHTMLAttributes<HTMLTextAreaElement>
>(function EuterpeTextarea({ className, rows = 4, ...rest }, ref) {
  return <textarea ref={ref} rows={rows} className={cn(FIELD, "resize-y", className)} {...rest} />;
});

export interface EuterpeSwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  /** Accessible name for the switch. */
  label: string;
}

export function EuterpeSwitch({ checked, onChange, disabled = false, label }: EuterpeSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        "no-drag relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors",
        focusRing,
        "disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none",
        checked ? "border-accent/50 bg-accent/40" : "border-surface-line bg-surface-overlay",
      )}
    >
      <span
        className={cn(
          "inline-block h-3.5 w-3.5 transform rounded-full bg-content transition-transform motion-reduce:transition-none",
          checked ? "translate-x-4" : "translate-x-1",
        )}
      />
    </button>
  );
}

export interface EuterpeCheckboxProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  /** Accessible name; rendered next to the box when `showLabel` is set. */
  label: string;
  description?: string;
  showLabel?: boolean;
}

export function EuterpeCheckbox({
  checked,
  onChange,
  disabled = false,
  label,
  description,
  showLabel = false,
}: EuterpeCheckboxProps) {
  return (
    <label className="inline-flex cursor-pointer items-center gap-2">
      <button
        type="button"
        role="checkbox"
        aria-checked={checked}
        aria-label={showLabel ? undefined : label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "grid h-4 w-4 shrink-0 place-items-center rounded border transition-colors",
          focusRing,
          "disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none",
          checked ? "border-accent bg-accent text-white" : "border-surface-line bg-surface-overlay",
        )}
      >
        {checked && <Check size={11} strokeWidth={3} />}
      </button>
      {showLabel && (
        <span className="text-xs text-content">
          {label}
          {description && <span className="block text-[11px] text-content-muted">{description}</span>}
        </span>
      )}
    </label>
  );
}

export interface RadioOption<T extends string> {
  value: T;
  label: string;
  description?: string;
  disabled?: boolean;
}

export interface EuterpeRadioGroupProps<T extends string> {
  value: T;
  onChange: (next: T) => void;
  options: ReadonlyArray<RadioOption<T>>;
  disabled?: boolean;
  /** Accessible name for the whole group. */
  label: string;
}

export function EuterpeRadioGroup<T extends string>({
  value,
  onChange,
  options,
  disabled = false,
  label,
}: EuterpeRadioGroupProps<T>) {
  return (
    <div role="radiogroup" aria-label={label} className="flex flex-wrap gap-2">
      {options.map((option) => {
        const selected = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={selected}
            disabled={disabled || option.disabled}
            onClick={() => onChange(option.value)}
            className={cn(
              "no-drag flex items-center gap-2 rounded-md border px-3 py-1.5 text-xs transition-colors",
              focusRing,
              "disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none",
              selected
                ? "border-accent/50 bg-accent/15 text-accent"
                : "border-surface-line bg-surface-overlay text-content-secondary hover:text-content",
            )}
          >
            <span
              className={cn(
                "grid h-3.5 w-3.5 place-items-center rounded-full border",
                selected ? "border-accent" : "border-surface-line",
              )}
            >
              {selected && <span className="h-1.5 w-1.5 rounded-full bg-accent" />}
            </span>
            <span>
              {option.label}
              {option.description && (
                <span className="block text-[11px] text-content-muted">{option.description}</span>
              )}
            </span>
          </button>
        );
      })}
    </div>
  );
}
