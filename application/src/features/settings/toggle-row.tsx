/**
 * Settings toggle row: a switch paired with its label and optional hint.
 */

import { EuterpeSwitch, SettingsRow } from "../../ui";

export function ToggleRow({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <SettingsRow label={label} hint={hint}>
      <EuterpeSwitch label={label} checked={checked} onChange={onChange} />
    </SettingsRow>
  );
}
