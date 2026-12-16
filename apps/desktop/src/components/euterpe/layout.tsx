/**
 * Layout components: ContentSurface, PageHeader, SectionHeader, SettingsGroup,
 * SettingsRow, EmptyState, LoadingState and StatTile.
 *
 * These define the vertical rhythm, card elevation and section headers shared
 * by every screen, so views only describe their content.
 */

import type { ReactNode } from "react";

import { cn } from "./core";

/** The standard bordered content card. */
export function ContentSurface({
  title,
  description,
  actions,
  children,
  className,
  bodyClassName,
}: {
  title?: string;
  description?: string;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
}) {
  return (
    <section className={cn("rounded-lg border border-surface-line bg-surface-raised", className)}>
      {(title || actions) && (
        <header className="flex items-start justify-between gap-3 border-b border-surface-line px-4 py-3">
          <div className="min-w-0">
            {title && <h2 className="text-sm font-semibold text-content">{title}</h2>}
            {description && <p className="mt-0.5 text-xs text-content-muted">{description}</p>}
          </div>
          {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      <div className={cn("p-4", bodyClassName)}>{children}</div>
    </section>
  );
}

/** Top-level page title used at the very top of a section view. */
export function PageHeader({
  title,
  description,
  actions,
}: {
  title: string;
  description?: string;
  actions?: ReactNode;
}) {
  return (
    <div className="mb-4 flex items-start justify-between gap-4">
      <div className="min-w-0">
        <h1 className="text-base font-semibold text-content">{title}</h1>
        {description && <p className="mt-1 text-xs text-content-muted">{description}</p>}
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}

/** Sub-heading used to split one page into named blocks. */
export function SectionHeader({
  title,
  description,
  actions,
  icon,
}: {
  title: string;
  description?: string;
  actions?: ReactNode;
  icon?: ReactNode;
}) {
  return (
    <div className="mb-2 flex items-center justify-between gap-3">
      <div className="flex min-w-0 items-center gap-2">
        {icon && <span className="text-content-muted">{icon}</span>}
        <div className="min-w-0">
          <h2 className="text-sm font-semibold text-content">{title}</h2>
          {description && <p className="text-xs text-content-muted">{description}</p>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}

/** A named group of settings rows. */
export function SettingsGroup({
  title,
  description,
  children,
  className,
}: {
  title?: string;
  description?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <ContentSurface title={title} description={description} className={className} bodyClassName="p-0">
      <div className="divide-y divide-surface-line">{children}</div>
    </ContentSurface>
  );
}

/** A single `label + hint -> control` row inside a `SettingsGroup`. */
export function SettingsRow({
  label,
  hint,
  children,
  htmlFor,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
  htmlFor?: string;
}) {
  return (
    <div className="flex items-center justify-between gap-4 px-4 py-3">
      <div className="min-w-0">
        <label htmlFor={htmlFor} className="text-xs font-medium text-content">
          {label}
        </label>
        {hint && <p className="mt-0.5 text-[11px] text-content-muted">{hint}</p>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

/** Centred placeholder for an empty collection. */
export function EmptyState({
  icon,
  title,
  hint,
  action,
}: {
  icon?: ReactNode;
  title: string;
  hint?: string;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 rounded-md border border-dashed border-surface-line px-4 py-10 text-center">
      {icon && <div className="text-content-muted">{icon}</div>}
      <p className="text-sm font-medium text-content-secondary">{title}</p>
      {hint && <p className="max-w-md text-xs text-content-muted">{hint}</p>}
      {action && <div className="mt-1">{action}</div>}
    </div>
  );
}

/** Minimal inline loading row. */
export function LoadingState({ label }: { label: string }) {
  return <p className="text-xs text-content-muted">{label}</p>;
}

/** A labelled metric tile. */
export function StatTile({
  label,
  value,
  hint,
}: {
  label: string;
  value: ReactNode;
  hint?: string;
}) {
  return (
    <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
      <div className="stat-label">{label}</div>
      <div className="stat-value mt-0.5">{value}</div>
      {hint && <div className="mt-0.5 text-[11px] text-content-muted">{hint}</div>}
    </div>
  );
}
