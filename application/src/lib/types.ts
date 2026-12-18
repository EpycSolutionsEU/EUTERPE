/**
 * TypeScript mirrors of the Rust types exposed by the Tauri command layer.
 *
 * Field naming follows the serialised JSON exactly: types defined in
 * `euterpe-core` keep snake_case field names, while the command-layer response
 * structs are camelCase. Do not "tidy" these names; they must match the wire.
 */

export type Direction = "input" | "output";

export interface Capabilities {
  backend: string;
  version: string;
  master_volume: boolean;
  device_volume: boolean;
  device_mute: boolean;
  default_device_switch: boolean;
  process_enumeration: boolean;
  per_process_volume: boolean;
  per_process_mute: boolean;
  input_metering: boolean;
  output_metering: boolean;
  notes: string[];
}

/**
 * Lifecycle state of the optional EUTERPE virtual audio device. Mirrors the
 * Rust `VirtualDeviceState`; the UI renders each value as its own honest state.
 */
export type VirtualDeviceWireState =
  | "not_installed"
  | "install_available"
  | "installing"
  | "installed_available"
  | "installed_disabled"
  | "error";

/** Installation scope for the virtual audio device driver. */
export type InstallTarget = "system" | "user";

/** A point-in-time report on the optional EUTERPE virtual audio device. */
export interface VirtualDeviceStatus {
  state: VirtualDeviceWireState;
  device_ids: string[];
  install_supported: boolean;
  /**
   * Installation scopes this platform really supports, as stable wire strings
   * (`"system"`, `"user"`). Empty when the platform ships no driver.
   */
  supported_targets: string[];
  detail: string;
}

export interface AudioDevice {
  id: string;
  name: string;
  direction: Direction;
  is_default: boolean;
  is_virtual: boolean;
  channels: number;
  sample_rate: number;
  volume: number | null;
  muted: boolean | null;
}

export type ProcessKind = "application" | "system" | "helper";

export interface AudioProcess {
  id: string;
  name: string;
  pid: number | null;
  bundle_id: string | null;
  is_outputting: boolean;
  volume: number | null;
  muted: boolean | null;
  kind: ProcessKind;
  executable: string | null;
  icon: string | null;
  /** Platform this source was discovered on (`macos` | `windows` | `linux` | `unknown`). */
  platform: string;
  /**
   * Verified native application identity the grouping was based on: a macOS
   * bundle id, a Windows `AppUserModelID`/package family name or a Linux desktop
   * application id. `null` when the application exposes none.
   */
  native_app_id: string | null;
  /** Every operating-system process currently folded into this application. */
  process_ids: number[];
  /** Every operating-system audio session folded into this application. */
  session_ids: string[];
}

export interface MeterLevel {
  peak: number;
  rms: number;
}

/**
 * Wire-level meter status for a source. `ok` means a real reading is present;
 * every other value explains why no level can be shown, so the UI never has to
 * render a missing reading as silence.
 */
export type MeterWireStatus = "ok" | "unsupported" | "unavailable" | "no_permission" | "error";

/** A metering result: a status plus the level when there is one. */
export interface MeterReading {
  status: MeterWireStatus;
  level: MeterLevel | null;
}

export interface AudioSnapshot {
  devices: AudioDevice[];
  processes: AudioProcess[];
  default_input: string | null;
  default_output: string | null;
  master_volume: number | null;
  master_muted: boolean | null;
  capabilities: Capabilities;
  taken_at_ms: number;
}

export interface DeviceRef {
  id: string;
  direction: Direction;
}

export interface StreamRef {
  peer: string;
  stream: string;
}

export type ChannelId =
  | { origin: "local_system" }
  | { origin: "local_device"; ref_id: DeviceRef }
  | { origin: "local_application"; ref_id: string }
  | { origin: "remote_incoming"; ref_id: StreamRef }
  | { origin: "remote_outgoing"; ref_id: StreamRef };

export interface MixerChannel {
  id: ChannelId;
  name: string;
  gain_db: number;
  muted: boolean;
  solo: boolean;
  level: MeterLevel;
  writable: boolean;
  routes: string[];
  kind: ProcessKind;
  icon: string | null;
}

export type ChannelCommand =
  | { op: "set_volume"; volume: number }
  | { op: "set_mute"; muted: boolean }
  | { op: "set_gain_db"; gain_db: number }
  | { op: "set_solo"; solo: boolean }
  | { op: "set_routes"; routes: string[] };

export interface TrustedPeer {
  device_id: string;
  device_name: string;
  platform: string;
  token: string;
  last_address: string | null;
}

export interface ChannelSetting {
  channel: ChannelId;
  gain_db: number;
  muted: boolean;
  solo: boolean;
  routes: string[];
}

export interface Profile {
  name: string;
  channels: ChannelSetting[];
}

export interface Config {
  device_id: string;
  device_name: string;
  dark_theme: boolean;
  language: string;
  control_port: number;
  audio_port: number;
  launch_at_startup: boolean;
  start_minimized: boolean;
  minimize_to_tray: boolean;
  error_reporting: boolean;
  show_helpers: boolean;
  /**
   * User-selected audio input device (uid) and its display name, or `null` to
   * follow the operating system's default input. EUTERPE never changes this on
   * its own and never switches the system default because a device appeared.
   */
  preferred_input_device: string | null;
  preferred_input_name: string | null;
  pairing: { pin: string; tokens: Record<string, string> };
  trusted_peers: TrustedPeer[];
  profiles: Profile[];
}

export interface DiagnosticsReport {
  uptime_ms: number;
  snapshots_taken: number;
  remote_commands_applied: number;
  remote_commands_rejected: number;
  control_frames_in: number;
  control_frames_out: number;
  audio_packets_in: number;
  audio_packets_out: number;
  audio_packets_lost: number;
  audio_packets_out_of_order: number;
  meter_streams_opened: number;
  backend_errors: number;
}

export interface DiscoveredPeer {
  instance: string;
  device_id: string | null;
  device_name: string | null;
  platform: string | null;
  app_version: string | null;
  host: string;
  address: string | null;
  port: number;
}

// camelCase responses (command-layer structs use serde rename_all = "camelCase").
export interface AppInfo {
  version: string;
  platform: string;
  backend: string;
  deviceId: string;
  deviceName: string;
}

export interface PairingInfo {
  pin: string;
  pairedDevices: string[];
}

export interface HostingStatus {
  enabled: boolean;
  address: string | null;
  peers: DiscoveredPeer[];
}

export interface PeerInfo {
  device_id: string;
  device_name: string;
  platform: string;
  app_version: string;
}

export interface PeerStatus {
  connected: boolean;
  peer: PeerInfo | null;
}

export interface StreamInfo {
  id: string;
  direction: string;
  peer: string;
  codec: string;
  bitrate: number;
  state: string;
}

export interface StreamsStatus {
  planeEnabled: boolean;
  streams: StreamInfo[];
  note: string;
}

export interface SettingsPatch {
  darkTheme?: boolean;
  deviceName?: string;
  language?: string;
  controlPort?: number;
  audioPort?: number;
  launchAtStartup?: boolean;
  startMinimized?: boolean;
  minimizeToTray?: boolean;
  errorReporting?: boolean;
  showHelpers?: boolean;
  /**
   * Selected input endpoint uid, or an empty string to follow the operating
   * system default input. EUTERPE stores this as its own capture preference and
   * never changes the macOS default input or switches it on its own.
   */
  preferredInputDevice?: string;
  /** Readable name for the selected input; ignored when the uid is empty. */
  preferredInputName?: string;
}

// ---------------------------------------------------------------------------
// Account, cloud sync and billing (mirrors of euterpe-core::net::cloud)
// ---------------------------------------------------------------------------

/**
 * A structured error returned by the cloud layer. Tauri rejects a cloud command
 * with this flat `{ code, message }` object rather than a string.
 */
export interface CloudError {
  code: string;
  message: string;
}

/** A one-time e-mail token handed back by the backend. */
export interface EmailTicket {
  kind: string;
  token: string;
  expiresAt: number;
  delivered: boolean;
}

/** The signed-in account, without secret material. */
export interface CloudAccount {
  id: string;
  email: string;
  displayName: string;
  emailVerified: boolean;
  createdAt: number;
}

/** A snapshot of the local account/cloud state. */
export interface CloudStatus {
  serverUrl: string;
  signedIn: boolean;
  syncEnabled: boolean;
  account: CloudAccount | null;
  pending: number;
  conflicts: number;
  revision: number;
}

/** The result of a registration/login, including any e-mail ticket. */
export interface CloudAuthView {
  status: CloudStatus;
  ticket: EmailTicket | null;
}

/** Summary of a completed synchronisation. */
export interface CloudSyncSummary {
  pulled: number;
  pushed: number;
  conflicts: number;
  revision: number;
}

/** Response to an e-mail-driven flow (verification/reset request). */
export interface ResetRequested {
  requested: boolean;
  ticket: EmailTicket | null;
}

/** A signed-in session (device login). */
export interface CloudSession {
  id: string;
  deviceId: string;
  deviceName: string;
  platform: string;
  createdAt: number;
  lastSeenAt: number;
  expiresAt: number;
  current: boolean;
}

/** Result of listing sessions. */
export interface SessionList {
  sessions: CloudSession[];
  currentSessionId: string;
}

/** A device registered to the account. */
export interface CloudDevice {
  deviceId: string;
  name: string;
  platform: string;
  createdAt: number;
  lastSeenAt: number;
}

/** A synchronised key/value record as stored server-side. */
export interface SyncRecord {
  key: string;
  value: string;
  revision: number;
  updatedAt: number;
  deleted: boolean;
}

/** A local change waiting to be uploaded. */
export interface PendingChange {
  key: string;
  value: string;
  updatedAt: number;
  deleted: boolean;
  baseRevision: number;
}

/** A key with an unresolved conflict between the local and server copies. */
export interface CloudConflict {
  key: string;
  local: PendingChange;
  server: SyncRecord;
}

/** A subscription plan. */
export interface CloudPlan {
  id: string;
  name: string;
  priceCents: number;
  currency: string;
  interval: string;
  features: string[];
}

/** The caller's effective entitlements. */
export interface Entitlements {
  planId: string;
  planName: string;
  status: string;
  features: string[];
  premium: boolean;
}

/** The caller's subscription. */
export interface SubscriptionView {
  planId: string;
  planName: string;
  status: string;
  cancelAtPeriodEnd: boolean;
  currentPeriodEnd: number;
  provider: string;
}

/** An invoice line. */
export interface InvoiceView {
  id: string;
  amountCents: number;
  currency: string;
  status: string;
  description: string;
  issuedAt: number;
  paidAt: number | null;
}

/** State of the payment integration for the deployment. */
export interface BillingStatus {
  provider: string;
  providerConfigured: boolean;
  checkoutAvailable: boolean;
  note: string;
}

/** Response to a checkout request. */
export interface CheckoutResponse {
  url: string;
  providerSessionId: string;
}
