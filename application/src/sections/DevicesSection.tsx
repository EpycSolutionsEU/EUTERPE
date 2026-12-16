/**
 * Devices: every enumerated audio endpoint with its live volume/mute and the
 * ability to switch the system default.
 */

import { MonitorSpeaker, Mic } from "lucide-react";
import type { ReactNode } from "react";

import { VolumeSlider } from "../components/controls";
import {
  ContentSurface,
  EmptyState,
  ErrorNote,
  EuterpeButton,
  EuterpeSwitch,
  StatusBadge,
} from "../components/euterpe";
import { api } from "../lib/api";
import { formatPercent, formatSampleRate } from "../lib/format";
import { useAction, useLoader, useMirrored } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type { AudioDevice, Capabilities, Direction } from "../lib/types";

function DeviceRow({
  device,
  capabilities,
  onSetDefault,
  onVolume,
  onMute,
}: {
  device: AudioDevice;
  capabilities: Capabilities;
  onSetDefault: () => void;
  onVolume: (volume: number) => void;
  onMute: (muted: boolean) => void;
}) {
  const { t, lang } = useI18n();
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
        {!device.is_default && (
          <EuterpeButton
            variant="secondary"
            disabled={!capabilities.default_device_switch}
            onClick={onSetDefault}
          >
            {t("devices.setDefault")}
          </EuterpeButton>
        )}
      </div>
    </div>
  );
}

export default function DevicesSection() {
  const { t } = useI18n();
  const snapshot = useLoader(api.refreshSnapshot, 5000);
  const action = useAction(snapshot.reload);

  const caps = snapshot.data?.capabilities;
  const devices = snapshot.data?.devices ?? [];
  const inputs = devices.filter((d) => d.direction === "input");
  const outputs = devices.filter((d) => d.direction === "output");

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
    direction: Direction,
    emptyTitle: string,
    icon: ReactNode,
  ) => {
    const group = direction === "input" ? inputs : outputs;
    return (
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
                  void action.run(
                    () => api.setDefaultDevice(direction, device.id),
                  )
                }
                onVolume={(volume) =>
                  void action.run(
                    () => api.setDeviceVolume(device.id, direction, volume),
                  )
                }
                onMute={(muted) =>
                  void action.run(() => api.setDeviceMute(device.id, direction, muted))
                }
              />
            ))}
          </div>
        )}
      </ContentSurface>
    );
  };

  return (
    <div className="space-y-4">
      {snapshot.error && <ErrorNote message={snapshot.error} />}
      {action.error && <ErrorNote message={action.error} />}
      {renderGroup(
        t("devices.outputDevices"),
        "output",
        t("devices.noOutputDevices"),
        <MonitorSpeaker size={16} />,
      )}
      {renderGroup(
        t("devices.inputDevices"),
        "input",
        t("devices.noInputDevices"),
        <Mic size={16} />,
      )}
    </div>
  );
}
