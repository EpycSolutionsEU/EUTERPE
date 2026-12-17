/**
 * EuterpeButton / EuterpeIconButton.
 *
 * One set of visual variants and size variants for every button in the app,
 * so no view styles a button on its own any more.
 */

import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";

import { cn, focusRing } from "./core";

export type ButtonVariant = "primary" | "secondary" | "tertiary" | "ghost" | "destructive";
export type ButtonSize = "sm" | "md" | "lg";

const BASE = cn(
  "no-drag inline-flex select-none items-center justify-center gap-2 rounded-md font-medium transition-colors",
  focusRing,
  "disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none",
);

const VARIANT: Record<ButtonVariant, string> = {
  primary: "bg-accent text-white hover:bg-accent-muted disabled:hover:bg-accent",
  secondary:
    "border border-surface-line bg-surface-overlay text-content hover:bg-surface-raised disabled:hover:bg-surface-overlay",
  tertiary: "text-accent hover:bg-accent/10 disabled:hover:bg-transparent",
  ghost:
    "text-content-secondary hover:bg-surface-overlay hover:text-content disabled:hover:bg-transparent disabled:hover:text-content-secondary",
  destructive:
    "border border-signal-bad/40 bg-signal-bad/10 text-signal-bad hover:bg-signal-bad/20 disabled:hover:bg-signal-bad/10",
};

const SIZE: Record<ButtonSize, string> = {
  sm: "h-7 px-2.5 text-xs",
  md: "h-9 px-3.5 text-sm",
  lg: "h-11 px-5 text-sm",
};

/** Square sizes keep icon-only buttons on the same axis as text buttons. */
const ICON_SIZE: Record<ButtonSize, string> = {
  sm: "h-7 w-7",
  md: "h-9 w-9",
  lg: "h-11 w-11",
};

const ICON_PX: Record<ButtonSize, number> = { sm: 14, md: 16, lg: 18 };

export interface EuterpeButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  icon?: ReactNode;
  iconRight?: ReactNode;
  /** Stretch to the full width of the container. */
  block?: boolean;
}

export const EuterpeButton = forwardRef<HTMLButtonElement, EuterpeButtonProps>(
  function EuterpeButton(
    { variant = "secondary", size = "md", icon, iconRight, block, className, children, type, ...rest },
    ref,
  ) {
    return (
      <button
        ref={ref}
        type={type ?? "button"}
        className={cn(BASE, VARIANT[variant], SIZE[size], block && "w-full", className)}
        {...rest}
      >
        {icon}
        {children}
        {iconRight}
      </button>
    );
  },
);

export interface EuterpeIconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Accessible name; also shown as the native tooltip. */
  label: string;
}

export const EuterpeIconButton = forwardRef<HTMLButtonElement, EuterpeIconButtonProps>(
  function EuterpeIconButton(
    { variant = "ghost", size = "md", label, className, children, type, ...rest },
    ref,
  ) {
    return (
      <button
        ref={ref}
        type={type ?? "button"}
        aria-label={label}
        title={label}
        className={cn(BASE, VARIANT[variant], ICON_SIZE[size], "p-0", className)}
        {...rest}
      >
        {children}
      </button>
    );
  },
);

/** Default icon pixel size for a given button size, for callers passing an icon. */
export function iconSizeFor(size: ButtonSize): number {
  return ICON_PX[size];
}
