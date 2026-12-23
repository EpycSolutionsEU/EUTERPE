/**
 * Audio design-system components — public entry point.
 *
 * - meters:    level maths, level/peak meters
 * - status:    status indicator badge
 * - controls:  mute button, volume control
 * - channel:   full mixer channel strip
 * - selectors: device/source pickers and the overflow trigger
 */

export { amplitudeToDb, AudioLevelMeter, AudioPeakMeter, formatDb, meterFraction, type AudioLevelMeterProps, type AudioPeakMeterProps, type MeterStatus } from "./meters";
export { AudioStatusIndicator, type AudioStatusIndicatorProps } from "./status";
export { AudioMuteButton, AudioVolumeControl, type AudioVolumeControlProps } from "./controls";
export { AudioChannel, type AudioChannelProps } from "./channel";
export { AudioDeviceSelector, AudioOverflowButton, AudioSourceSelector, type AudioDeviceSelectorProps, type AudioSourceSelectorProps } from "./selectors";
