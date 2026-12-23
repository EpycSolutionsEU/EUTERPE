/**
 * EUTERPE design system — public entry point.
 *
 * Import UI from here (`ui/`) rather than styling elements locally, so sizes,
 * spacing, colours and interaction states stay consistent.
 *
 * - base:     buttons, slider, form fields, selects
 * - audio:    meters, channel strips, audio selectors and controls
 * - layout:   navigation shell, surfaces, section and settings scaffolding
 * - feedback: badges, notes, overlays, dialogs, toasts, progress
 * - icons:    icons that `lucide-react` does not ship
 */

export { cn, focusRing } from "./core";

export { Volume3, type EuterpeIconProps } from "./icons";

export {
  EuterpeButton,
  EuterpeIconButton,
  iconSizeFor,
  type ButtonSize,
  type ButtonVariant,
  type EuterpeButtonProps,
  type EuterpeIconButtonProps,
} from "./button";

export { EuterpeSlider, type EuterpeSliderProps } from "./slider";

export {
  EuterpeCheckbox,
  EuterpeInput,
  EuterpeRadioGroup,
  EuterpeSwitch,
  EuterpeTextarea,
  type EuterpeCheckboxProps,
  type EuterpeRadioGroupProps,
  type EuterpeSwitchProps,
  type RadioOption,
} from "./fields";

export {
  EuterpeDropdown,
  EuterpeSelect,
  type DropdownTriggerProps,
  type EuterpeDropdownProps,
  type EuterpeSelectProps,
  type SelectOption,
} from "./select";

export {
  ErrorNote,
  ProgressIndicator,
  StatusBadge,
  type ProgressIndicatorProps,
  type StatusBadgeProps,
  type StatusTone,
} from "./status";

export {
  Dialog,
  DropdownMenuItem,
  Popover,
  ToastProvider,
  Tooltip,
  useToast,
  type DialogProps,
  type DropdownMenuItemProps,
  type ToastMessage,
  type TooltipProps,
} from "./overlays";

export {
  ContentSurface,
  EmptyState,
  LoadingState,
  PageHeader,
  SectionHeader,
  SettingsGroup,
  SettingsRow,
  StatTile,
} from "./layout";

export {
  AppTopbar,
  FloatingBottomNavigation,
  NavigationItem,
  type NavigationItemProps,
} from "./navigation";

export {
  amplitudeToDb,
  AudioChannel,
  AudioDeviceSelector,
  AudioLevelMeter,
  AudioMuteButton,
  AudioOverflowButton,
  AudioPeakMeter,
  AudioSourceSelector,
  AudioStatusIndicator,
  AudioVolumeControl,
  formatDb,
  meterFraction,
  type AudioChannelProps,
  type AudioDeviceSelectorProps,
  type AudioLevelMeterProps,
  type AudioSourceSelectorProps,
  type AudioStatusIndicatorProps,
  type AudioVolumeControlProps,
  type MeterStatus,
} from "./audio";
