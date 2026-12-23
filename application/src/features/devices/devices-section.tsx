/**
 * Devices: every enumerated audio endpoint with its live volume/mute and the
 * ability to switch the system default.
 */

import { Bluetooth, MonitorSpeaker, Mic } from "lucide-react";
import type { ReactNode } from "react";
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
import { formatPercent, formatSampleRate } from "../../lib/format";
import { useAction, useLoader, useMirrored } from "../../lib/hooks";
import { useLang } from "../../lib/i18n";
import type { AudioDevice, Capabilities } from "../../lib/types";

function DeviceRow({
  device,
  capabilities,
  onSetDefault,
  onConnect,
  onVolume,
  onMute,
}: {
  device: AudioDevice;
  capabilities: Capabilities;
  onSetDefault: () => void;
  onConnect: () => void;
  onVolume: (volume: number) => void;
  onMute: (muted: boolean) => void;
}) {
  const { t } = useTranslation();
  const lang = useLang();
  const [volume, setVolume] = useMirrored(device.volume, 0);

  return (
    <div className="flex flex-col gap-2 rounded-md border border-surface-line bg-surface-overlay p-3">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate text-xs font-medium text-content">{device.name}</div>
          <div className="font-mono text-[11px] text-content-muted">
            {t("devices.channelsSpec", {
              count: device.channels,
              rate: formatSampleRate(device.sample_rate, lang),
            })}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          {device.is_default && <StatusBadge tone="good">{t("devices.default")}</StatusBadge>}
          {device.is_bluetooth && <StatusBadge tone="neutral">{t("devices.bluetooth")}</StatusBadge>}
          {device.is_virtual && <StatusBadge tone="accent">{t("devices.virtual")}</StatusBadge>}
        </div>
      </div>

      {device.volume != null ? (
        <div className="flex items-center gap-2">
          <VolumeSlider
            value={volume}
            disabled={!capabilities.device_volume}
            onChange={(next) => {
              setVolume(next);
              onVolume(next);
            }}
          />
          <span className="w-10 shrink-0 text-right font-mono text-[11px] text-content-secondary">
            {formatPercent(volume, t("common.na"))}
          </span>
        </div>
      ) : (
        <p className="text-[11px] text-content-muted">{t("devices.volNotExposed")}</p>
      )}

      <div className="flex items-center justify-between">
        <span className="flex items-center gap-2 text-[11px] text-content-secondary">
          {t("common.muted")}
          <EuterpeSwitch
            label={t("devices.muteLabel", { name: device.name })}
            checked={device.muted ?? false}
            disabled={!capabilities.device_mute || device.muted == null}
            onChange={onMute}
          />
        </span>
        {!device.is_default &&
          (device.is_bluetooth && capabilities.wireless_connect ? (
            // A wireless endpoint (Bluetooth or Apple Continuity) is connected
            // by opening it, which is what makes the operating system bring the
            // link up; it is then selected as the system default as well.
            <EuterpeButton
              variant="secondary"
              title={t("devices.connectHint")}
              onClick={onConnect}
            >
              {t("devices.connect")}
            </EuterpeButton>
          ) : (
            <EuterpeButton
              variant="secondary"
              disabled={!capabilities.default_device_switch}
              onClick={onSetDefault}
            >
              {t("devices.setDefault")}
            </EuterpeButton>
          ))}
      </div>
    </div>
  );
}

export default function DevicesSection() {
  const { t } = useTranslation();
  const snapshot = useLoader(api.refreshSnapshot, 1500);
  const action = useAction(snapshot.reload);

  const caps = snapshot.data?.capabilities;
  const devices = snapshot.data?.devices ?? [];
  // Bluetooth endpoints get their own "Connected devices" area and are kept out
  // of the direction groups so every endpoint appears exactly once.
  const connected = devices.filter((d) => d.is_bluetooth);
  const inputs = devices.filter((d) => d.direction === "input" && !d.is_bluetooth);
  const outputs = devices.filter((d) => d.direction === "output" && !d.is_bluetooth);

  if (!caps) {
    return (
      <div className="space-y-4">
        {snapshot.error && <ErrorNote message={snapshot.error} />}
        {!snapshot.error && <p className="text-xs text-content-muted">{t("devices.loading")}</p>}
      </div>
    );
  }

  const renderGroup = (
    title: string,
    group: AudioDevice[],
    emptyTitle: string,
    icon: ReactNode,
  ) => (
    <ContentSurface
      title={title}
      description={
        group.length === 1
          ? t("devices.endpointsOne", { count: group.length })
          : t("devices.endpointsMany", { count: group.length })
      }
      actions={<span className="text-content-muted">{icon}</span>}
    >
      {group.length === 0 ? (
        <EmptyState title={emptyTitle} />
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {group.map((device) => (
            <DeviceRow
              key={`${device.direction}:${device.id}`}
              device={device}
              capabilities={caps}
              onSetDefault={() =>
                void action.run(() => api.setDefaultDevice(device.direction, device.id))
              }
              onConnect={() =>
                void action.run(() => api.connectDevice(device.direction, device.id))
              }
              onVolume={(volume) =>
                void action.run(() => api.setDeviceVolume(device.id, device.direction, volume))
              }
              onMute={(muted) =>
                void action.run(() => api.setDeviceMute(device.id, device.direction, muted))
              }
            />
          ))}
        </div>
      )}
    </ContentSurface>
  );

  return (
    <div className="space-y-4">
      {snapshot.error && <ErrorNote message={snapshot.error} />}
      {action.error && <ErrorNote message={action.error} />}
      {renderGroup(
        t("devices.connectedDevices"),
        connected,
        t("devices.noConnectedDevices"),
        <Bluetooth size={16} />,
      )}
      {renderGroup(
        t("devices.outputDevices"),
        outputs,
        t("devices.noOutputDevices"),
        <MonitorSpeaker size={16} />,
      )}
      {renderGroup(
        t("devices.inputDevices"),
        inputs,
        t("devices.noInputDevices"),
        <Mic size={16} />,
      )}
    </div>
  );
}
