/**
 * Remote Mixer: control the audio of the connected peer.
 *
 * The peer's snapshot is fetched over the control plane and each control maps to
 * a `remote_command`. This view works with streaming disabled — it is pure
 * control, not audio transport.
 */

import { Gauge, RefreshCw, Volume2, VolumeX } from "lucide-react";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

import { VolumeSlider } from "../../ui/volume-slider";
import {
  ContentSurface,
  EmptyState,
  ErrorNote,
  EuterpeButton,
  EuterpeSwitch,
  StatusBadge,
} from "../../ui";
import { api } from "../../lib/api";
import { formatPercent } from "../../lib/format";
import { useAction, useLoader, useMirrored } from "../../lib/hooks";
import type { AudioProcess, AudioSnapshot, ChannelCommand, ChannelId, Direction } from "../../lib/types";

function RemoteVolumeRow({
  label,
  deviceId,
  direction: dir,
  volume,
  muted,
  canVolume,
  canMute,
  onCommand,
}: {
  label: string;
  deviceId: string;
  direction: Direction;
  volume: number | null;
  muted: boolean | null;
  canVolume: boolean;
  canMute: boolean;
  onCommand: (id: ChannelId, command: ChannelCommand) => void;
}) {
  const { t } = useTranslation();
  const [value, setValue] = useMirrored(volume, 0);
  const id: ChannelId = { origin: "local_device", ref_id: { id: deviceId, direction: dir } };

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-surface-line py-2 last:border-b-0">
      <span className="w-full shrink-0 truncate text-xs text-content-secondary sm:w-44">{label}</span>
      <VolumeSlider
        value={value}
        disabled={!canVolume || volume == null}
        onChange={(next) => {
          setValue(next);
          onCommand(id, { op: "set_volume", volume: next });
        }}
      />
      <span className="w-12 shrink-0 text-right font-mono text-[11px] text-content-secondary">
        {volume == null ? t("common.na") : formatPercent(value)}
      </span>
      <EuterpeSwitch
        label={t("remoteMixer.muteLabel", { name: label })}
        disabled={!canMute || muted == null}
        checked={muted ?? false}
        onChange={(next) => onCommand(id, { op: "set_mute", muted: next })}
      />
    </div>
  );
}

function RemoteApplicationRow({
  process,
  canVolume,
  canMute,
  onCommand,
}: {
  process: AudioProcess;
  canVolume: boolean;
  canMute: boolean;
  onCommand: (id: ChannelId, command: ChannelCommand) => void;
}) {
  const { t } = useTranslation();
  const [value, setValue] = useMirrored(process.volume, 0);
  const id: ChannelId = { origin: "local_application", ref_id: process.id };

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-surface-line py-2 last:border-b-0">
      <span
        className="w-full shrink-0 truncate text-xs text-content-secondary sm:w-44"
        title={process.bundle_id ?? undefined}
      >
        {process.name}
      </span>
      <VolumeSlider
        value={value}
        disabled={!canVolume || process.volume == null}
        onChange={(next) => {
          setValue(next);
          onCommand(id, { op: "set_volume", volume: next });
        }}
      />
      <span className="w-12 shrink-0 text-right font-mono text-[11px] text-content-secondary">
        {process.volume == null ? t("common.na") : formatPercent(value)}
      </span>
      <EuterpeSwitch
        label={t("remoteMixer.muteLabel", { name: process.name })}
        disabled={!canMute || process.muted == null}
        checked={process.muted ?? false}
        onChange={(next) => onCommand(id, { op: "set_mute", muted: next })}
      />
    </div>
  );
}

export default function RemoteMixerSection() {
  const { t } = useTranslation();
  const peer = useLoader(api.peer, 5000);
  const connected = peer.data?.connected ?? false;

  const remote = useLoader<AudioSnapshot | null>(async () => {
    if (!connected) return null;
    // Let a failure propagate so the view can show why the snapshot is
    // missing instead of pretending there is no session.
    return await api.remoteSnapshot();
  }, 5000);

  // The loader only runs on mount and on its timer, so a newly established
  // session would keep showing "no device connected" until the next tick.
  // Pull a snapshot immediately when the session becomes connected.
  const reloadRemote = remote.reload;
  const wasConnected = useRef(false);
  useEffect(() => {
    if (connected && !wasConnected.current) reloadRemote();
    wasConnected.current = connected;
  }, [connected, reloadRemote]);

  const action = useAction(remote.reload);
  const snap = remote.data;

  const command = (id: ChannelId, cmd: ChannelCommand) => {
    void action.run(() => api.remoteCommand(id, cmd));
  };

  const caps = snap?.capabilities;
  const canMaster = caps?.master_volume ?? false;
  const masterId: ChannelId = { origin: "local_system" };
  const [masterVolume, setMasterVolume] = useMirrored(snap?.master_volume, 0);

  return (
    <div className="space-y-4">
      {action.error && <ErrorNote message={action.error} />}
      {connected && remote.error && <ErrorNote message={remote.error} />}

      <ContentSurface
        title={t("remoteMixer.title")}
        description={t("remoteMixer.desc")}
        actions={
          <div className="flex items-center gap-2">
            <StatusBadge tone={connected ? "good" : "neutral"}>
              {connected ? t("remoteMixer.connected") : t("remoteMixer.noSession")}
            </StatusBadge>
            <EuterpeButton
              variant="secondary"
              disabled={!connected}
              onClick={remote.reload}
            >
              <RefreshCw size={14} />
              {t("common.refresh")}
            </EuterpeButton>
          </div>
        }
      >
        {!connected ? (
          <EmptyState
            icon={<Gauge size={22} />}
            title={t("remoteMixer.noDevice")}
            hint={t("remoteMixer.noDeviceHint")}
          />
        ) : !snap ? (
          <p className="text-xs text-content-muted">{t("remoteMixer.loading")}</p>
        ) : (
          <div className="space-y-5">
            <div className="rounded-md border border-surface-line bg-surface-overlay p-3">
              <div className="mb-2 flex items-center justify-between">
                <span className="text-xs font-medium text-content-secondary">
                  {t("remoteMixer.systemOutput")}
                </span>
                <span className="font-mono text-[11px] text-content-muted">
                  {peer.data?.peer?.device_name} · {snap.capabilities.backend}
                </span>
              </div>
              <div className="flex items-center gap-3">
                <EuterpeButton
                  variant="secondary"
                  disabled={!canMaster}
                  onClick={() => command(masterId, { op: "set_mute", muted: !(snap.master_muted ?? false) })}
                >
                  {snap.master_muted ? <VolumeX size={13} /> : <Volume2 size={13} />}
                  {snap.master_muted ? t("common.unmute") : t("common.mute")}
                </EuterpeButton>
                <VolumeSlider
                  value={masterVolume}
                  disabled={!canMaster || snap.master_volume == null}
                  onChange={(next) => {
                    setMasterVolume(next);
                    command(masterId, { op: "set_volume", volume: next });
                  }}
                />
                <span className="w-12 shrink-0 text-right font-mono text-[11px] text-content-secondary">
                  {snap.master_volume == null ? t("common.na") : formatPercent(masterVolume)}
                </span>
              </div>
            </div>

            <div>
              <div className="stat-label mb-1">{t("remoteMixer.outputDevices")}</div>
              {snap.devices.filter((d) => d.direction === "output").length === 0 ? (
                <p className="text-xs text-content-muted">{t("remoteMixer.noOutputDevices")}</p>
              ) : (
                snap.devices
                  .filter((d) => d.direction === "output")
                  .map((device) => (
                    <RemoteVolumeRow
                      key={`${device.direction}:${device.id}`}
                      label={device.name}
                      deviceId={device.id}
                      direction={device.direction}
                      volume={device.volume}
                      muted={device.muted}
                      canVolume={caps?.device_volume ?? false}
                      canMute={caps?.device_mute ?? false}
                      onCommand={command}
                    />
                  ))
              )}
            </div>

            <div>
              <div className="stat-label mb-1">{t("remoteMixer.inputDevices")}</div>
              {snap.devices.filter((d) => d.direction === "input").length === 0 ? (
                <p className="text-xs text-content-muted">{t("remoteMixer.noInputDevices")}</p>
              ) : (
                snap.devices
                  .filter((d) => d.direction === "input")
                  .map((device) => (
                    <RemoteVolumeRow
                      key={`${device.direction}:${device.id}`}
                      label={device.name}
                      deviceId={device.id}
                      direction={device.direction}
                      volume={device.volume}
                      muted={device.muted}
                      canVolume={caps?.device_volume ?? false}
                      canMute={caps?.device_mute ?? false}
                      onCommand={command}
                    />
                  ))
              )}
            </div>

            <div>
              <div className="stat-label mb-1">{t("remoteMixer.applications")}</div>
              {snap.processes.length === 0 ? (
                <p className="text-xs text-content-muted">
                  {caps?.process_enumeration
                    ? t("remoteMixer.noAppSessions")
                    : t("remoteMixer.noAppSessionsUnsupported")}
                </p>
              ) : (
                snap.processes.map((process) => (
                  <RemoteApplicationRow
                    key={process.id}
                    process={process}
                    canVolume={caps?.per_process_volume ?? false}
                    canMute={caps?.per_process_mute ?? false}
                    onCommand={command}
                  />
                ))
              )}
            </div>
          </div>
        )}
      </ContentSurface>
    </div>
  );
}
