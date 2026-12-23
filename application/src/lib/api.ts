/**
 * Typed wrappers around the Tauri command bridge.
 *
 * Every function maps 1:1 to a `#[tauri::command]` in
 * `application/src-tauri/src/commands.rs`. Argument keys are camelCase because
 * Tauri converts them back to the snake_case Rust parameter names.
 */

import { invoke } from "@tauri-apps/api/core";

import type {
  AppInfo,
  AudioSnapshot,
  BillingStatus,
  Capabilities,
  ChannelCommand,
  ChannelId,
  CheckoutResponse,
  CloudAuthView,
  CloudConflict,
  CloudDevice,
  CloudPlan,
  CloudStatus,
  CloudSyncSummary,
  Config,
  DiagnosticsReport,
  Direction,
  DiscoveredPeer,
  DuckingConfig,
  DuckingStatus,
  Entitlements,
  HostingStatus,
  InvoiceView,
  MeterReading,
  MixerChannel,
  PairingInfo,
  PeerStatus,
  Profile,
  ResetRequested,
  SessionList,
  SettingsPatch,
  StreamsStatus,
  SubscriptionView,
  TrustedPeer,
  TrayConfig,
  InstallTarget,
  VirtualDeviceStatus,
} from "./types";

/**
 * Whether the page is hosted by the Tauri webview.
 *
 * Tauri injects `window.__TAURI_INTERNALS__` before any page script runs. When
 * it is missing the frontend was loaded outside the desktop shell (for example
 * the Vite URL opened in a browser) and no command or event API can work.
 */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Serialise a channel id into the wire string the core expects. */
export function channelWire(id: ChannelId): string {
  return JSON.stringify(id);
}

export const api = {
  // Application info -------------------------------------------------------
  appInfo: () => invoke<AppInfo>("app_info"),
  capabilities: () => invoke<Capabilities>("get_capabilities"),
  /** State of the optional EUTERPE virtual audio device (real driver probe). */
  virtualDevice: () => invoke<VirtualDeviceStatus>("get_virtual_device"),
  /** Download the driver package from the EUTERPE release and store it locally. */
  downloadVirtualDevice: () => invoke<VirtualDeviceStatus>("download_virtual_device"),
  /** Install the stored driver package for the chosen scope (may prompt for admin). */
  installVirtualDevice: (target: InstallTarget) =>
    invoke<VirtualDeviceStatus>("install_virtual_device", { target }),
  /** Remove the installed driver from its configured scope. */
  uninstallVirtualDevice: () => invoke<VirtualDeviceStatus>("uninstall_virtual_device"),

  // Local audio ------------------------------------------------------------
  snapshot: () => invoke<AudioSnapshot>("get_snapshot"),
  refreshSnapshot: () => invoke<AudioSnapshot>("refresh_snapshot"),
  channels: () => invoke<MixerChannel[]>("get_channels"),
  meter: (deviceId: string, direction: Direction) =>
    invoke<MeterReading>("get_meter", { deviceId, direction }),
  /** Live levels for several sources at once, in the order the sources are given. */
  channelMeters: (sources: ChannelId[]) =>
    invoke<MeterReading[]>("get_channel_meters", { sources }),

  setMasterVolume: (volume: number) => invoke<void>("set_master_volume", { volume }),
  setMasterMute: (muted: boolean) => invoke<void>("set_master_mute", { muted }),
  setDeviceVolume: (id: string, direction: Direction, volume: number) =>
    invoke<void>("set_device_volume", { id, direction, volume }),
  setDeviceMute: (id: string, direction: Direction, muted: boolean) =>
    invoke<void>("set_device_mute", { id, direction, muted }),
  setProcessVolume: (id: string, volume: number) =>
    invoke<void>("set_process_volume", { id, volume }),
  setProcessMute: (id: string, muted: boolean) =>
    invoke<void>("set_process_mute", { id, muted }),
  /** Bring an application's window to the foreground. */
  activateProcess: (id: string) =>
    invoke<void>("activate_process", { id }),
  /** Route one application's output to a chosen output endpoint. */
  setProcessRoute: (id: string, device: string) =>
    invoke<void>("set_process_route", { id, device }),
  setDefaultDevice: (direction: Direction, id: string) =>
    invoke<void>("set_default_device", { direction, id }),
  /** Actively connect a wireless endpoint and make it the system default. */
  connectDevice: (direction: Direction, id: string) =>
    invoke<void>("connect_device", { direction, id }),

  /** Apply a mixer command to a channel (local or remote). */
  applyChannelCommand: (id: ChannelId, command: ChannelCommand) =>
    invoke<void>("apply_channel_command", { channel: channelWire(id), command }),

  // Configuration ----------------------------------------------------------
  config: () => invoke<Config>("get_config"),
  updateSettings: (patch: SettingsPatch) => invoke<Config>("update_settings", { patch }),
  /** Persisted tray layout (density, pinned, hidden and reordered channels). */
  trayConfig: () => invoke<TrayConfig>("get_tray_config"),
  setTrayConfig: (tray: TrayConfig) => invoke<TrayConfig>("set_tray_config", { tray }),
  /** Persisted ducking configuration (master switch, grace, registry, profiles). */
  duckingConfig: () => invoke<DuckingConfig>("get_ducking"),
  setDuckingConfig: (ducking: DuckingConfig) =>
    invoke<DuckingConfig>("set_ducking", { ducking }),
  /** Live ducking status: master, active profile and grace state. */
  duckingStatus: () => invoke<DuckingStatus>("get_ducking_status"),

  // Pairing ----------------------------------------------------------------
  pairing: () => invoke<PairingInfo>("get_pairing"),
  regeneratePin: () => invoke<PairingInfo>("regenerate_pin"),
  revokeDevice: (deviceId: string) => invoke<PairingInfo>("revoke_device", { deviceId }),
  trustedPeers: () => invoke<TrustedPeer[]>("get_trusted_peers"),
  removeTrustedPeer: (deviceId: string) =>
    invoke<TrustedPeer[]>("remove_trusted_peer", { deviceId }),

  // Profiles ---------------------------------------------------------------
  profiles: () => invoke<Profile[]>("get_profiles"),
  saveProfile: (name: string) => invoke<Profile[]>("save_profile", { name }),
  applyProfile: (name: string) => invoke<void>("apply_profile", { name }),
  deleteProfile: (name: string) => invoke<Profile[]>("delete_profile", { name }),

  // Hosting and discovery --------------------------------------------------
  hosting: () => invoke<HostingStatus>("get_hosting"),
  startHosting: () => invoke<HostingStatus>("start_hosting"),
  stopHosting: () => invoke<HostingStatus>("stop_hosting"),
  discoverPeers: () => invoke<DiscoveredPeer[]>("discover_peers"),

  // Outbound peer session --------------------------------------------------
  peer: () => invoke<PeerStatus>("get_peer"),
  connectPeer: (address: string, pin?: string | null, token?: string | null) =>
    invoke<PeerStatus>("connect_peer", { address, pin: pin ?? null, token: token ?? null }),
  disconnectPeer: () => invoke<PeerStatus>("disconnect_peer"),
  remoteSnapshot: () => invoke<AudioSnapshot>("remote_snapshot"),
  remoteCommand: (id: ChannelId, command: ChannelCommand) =>
    invoke<void>("remote_command", { channel: channelWire(id), command }),

  // Streams and diagnostics ------------------------------------------------
  streams: () => invoke<StreamsStatus>("get_streams"),
  diagnostics: () => invoke<DiagnosticsReport>("get_diagnostics"),

  // Account and cloud session ----------------------------------------------
  cloudStatus: () => invoke<CloudStatus>("cloud_status"),
  cloudRegister: (email: string, password: string, displayName?: string | null) =>
    invoke<CloudAuthView>("cloud_register", {
      email,
      password,
      displayName: displayName ?? null,
    }),
  cloudLogin: (email: string, password: string) =>
    invoke<CloudAuthView>("cloud_login", { email, password }),
  cloudLogout: () => invoke<CloudStatus>("cloud_logout"),
  cloudRefreshAccount: () => invoke<CloudStatus>("cloud_refresh_account"),
  cloudVerifyEmail: (token: string) => invoke<CloudStatus>("cloud_verify_email", { token }),
  cloudRequestVerification: () => invoke<ResetRequested>("cloud_request_verification"),
  cloudRequestPasswordReset: (email: string) =>
    invoke<ResetRequested>("cloud_request_password_reset", { email }),
  cloudConfirmPasswordReset: (token: string, password: string) =>
    invoke<CloudStatus>("cloud_confirm_password_reset", { token, password }),
  cloudUpdateProfile: (displayName?: string | null, email?: string | null) =>
    invoke<CloudStatus>("cloud_update_profile", {
      displayName: displayName ?? null,
      email: email ?? null,
    }),
  cloudChangePassword: (currentPassword: string, newPassword: string) =>
    invoke<void>("cloud_change_password", { currentPassword, newPassword }),
  cloudSessions: () => invoke<SessionList>("cloud_sessions"),
  cloudRevokeSession: (id: string) => invoke<SessionList>("cloud_revoke_session", { id }),
  cloudRevokeOtherSessions: () => invoke<SessionList>("cloud_revoke_other_sessions"),
  cloudDevices: () => invoke<CloudDevice[]>("cloud_devices"),
  cloudRevokeDevice: (id: string) => invoke<CloudDevice[]>("cloud_revoke_device", { id }),

  // Cloud sync -------------------------------------------------------------
  setCloudSyncEnabled: (enabled: boolean) =>
    invoke<CloudStatus>("cloud_set_sync_enabled", { enabled }),
  cloudSyncNow: () => invoke<CloudSyncSummary>("cloud_sync_now"),
  cloudConflicts: () => invoke<CloudConflict[]>("cloud_conflicts"),
  cloudResolveConflict: (key: string, useServer: boolean) =>
    invoke<CloudStatus>("cloud_resolve_conflict", { key, useServer }),

  // Plans and billing ------------------------------------------------------
  cloudPlans: () => invoke<CloudPlan[]>("cloud_plans"),
  cloudBillingStatus: () => invoke<BillingStatus>("cloud_billing_status"),
  cloudEntitlements: () => invoke<Entitlements>("cloud_entitlements"),
  cloudSubscription: () => invoke<SubscriptionView | null>("cloud_subscription"),
  cloudInvoices: () => invoke<InvoiceView[]>("cloud_invoices"),
  cloudCheckout: (planId: string, successUrl: string, cancelUrl: string) =>
    invoke<CheckoutResponse>("cloud_checkout", { planId, successUrl, cancelUrl }),
  cloudCancelSubscription: () => invoke<void>("cloud_cancel_subscription"),
  /** Hand an external http(s) URL (e.g. a checkout page) to the OS browser. */
  openExternal: (url: string) => invoke<void>("cloud_open_url", { url }),
};

/** Human-readable message from a rejected command. */
export function apiError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  // Cloud commands reject with a structured `{ code, message }` object.
  if (err && typeof err === "object" && "message" in err) {
    const message = (err as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return String(err);
}
