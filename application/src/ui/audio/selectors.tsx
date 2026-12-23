/**
 * Audio selectors and the icon-only overflow trigger.
 */

import type { ReactNode } from "react";

import { EuterpeIconButton } from "../button";
import { EuterpeSelect, type SelectOption } from "../select";

export interface AudioDeviceSelectorProps {
  /** Accessible name for the selector. */
  label: string;
  devices: ReadonlyArray<{ id: string; name: string; is_default: boolean; is_virtual: boolean }>;
  value: string | null;
  onChange: (id: string) => void;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}

/** Device picker; annotates the system default and virtual devices. */
export function AudioDeviceSelector({
  label,
  devices,
  value,
  onChange,
  placeholder,
  disabled = false,
  className,
}: AudioDeviceSelectorProps) {
  const options: SelectOption[] = devices.map((device) => ({
    value: device.id,
    label: device.name,
    description: [
      device.is_default ? "system default" : null,
      device.is_virtual ? "virtual" : null,
    ]
      .filter(Boolean)
      .join(" · ") || undefined,
  }));
  return (
    <EuterpeSelect
      label={label}
      value={value}
      options={options}
      onChange={onChange}
      placeholder={placeholder}
      disabled={disabled}
      className={className}
    />
  );
}

export interface AudioSourceSelectorProps {
  label: string;
  sources: ReadonlyArray<{ id: string; name: string; description?: string }>;
  value: string | null;
  onChange: (id: string) => void;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}

/** Generic source picker for the mixer's secondary controls. */
export function AudioSourceSelector({
  label,
  sources,
  value,
  onChange,
  placeholder,
  disabled = false,
  className,
}: AudioSourceSelectorProps) {
  return (
    <EuterpeSelect
      label={label}
      value={value}
      options={sources.map((source) => ({
        value: source.id,
        label: source.name,
        description: source.description,
      }))}
      onChange={onChange}
      placeholder={placeholder}
      disabled={disabled}
      className={className}
    />
  );
}

/** Small helper so callers can render an icon-only overflow control. */
export function AudioOverflowButton({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <EuterpeIconButton label={label} size="sm" onClick={onClick}>
      {children}
    </EuterpeIconButton>
  );
}
