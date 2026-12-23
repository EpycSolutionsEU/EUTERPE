/**
 * Overview: a single-screen summary of the running host — backend identity,
 * system output, hosting/connection state, audio inventory and activity.
 */

import { Info, MonitorSpeaker, Network, Volume2, VolumeX } from "lucide-react";
import { useTranslation } from "react-i18next";

import { VolumeSlider } from "../../ui/volume-slider";
import {
  ContentSurface,
  EmptyState,
  ErrorNote,
  EuterpeButton,
  EuterpeSwitch,
  StatTile,
  StatusBadge,
} from "../../ui";
import { api } from "../../lib/api";
import { formatCount, formatPercent, formatUptime } from "../../lib/format";
import { useAction, useAudioChangeListener, useLoader, useMirrored } from "../../lib/hooks";
import { useLang } from "../../lib/i18n";

export default function OverviewSection() {
  const { t } = useTranslation();
  const lang = useLang();
  const snapshot = useLoader(api.refreshSnapshot, 1500);
  const diagnostics = useLoader(api.diagnostics, 2000);
  const hosting = useLoader(api.hosting, 5000);
  const peer = useLoader(api.peer, 5000);
  const info = useLoader(api.appInfo);
  const action = useAction(snapshot.reload);

  // Follow changes the user made outside EUTERPE: a default-device switch or a
  // volume/mute change from the keyboard or the macOS menu-bar slider.
  useAudioChangeListener(() => {
    snapshot.reload();
    diagnostics.reload();
  });

  const snap = snapshot.data;
  const [masterVolume, setMasterVolume] = useMirrored(snap?.master_volume, 0);

  const inputDevices = snap?.devices.filter((d) => d.direction === "input") ?? [];
  const outputDevices = snap?.devices.filter((d) => d.direction === "output") ?? [];
  const outputting = snap?.processes.filter((p) => p.is_outputting).length ?? 0;

  return (
    <div className="space-y-4">
      {snapshot.error && <ErrorNote message={snapshot.error} />}
      {action.error && <ErrorNote message={action.error} />}

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatTile
          label={t("overview.backend")}
          value={snap?.capabilities.backend ?? info.data?.backend ?? "—"}
          hint={snap ? t("overview.engineHint", { version: snap.capabilities.version }) : undefined}
        />
        <StatTile label={t("overview.platform")} value={info.data?.platform ?? "—"} />
        <StatTile
          label={t("overview.devices")}
          value={formatCount(snap?.devices.length ?? 0, lang)}
          hint={t("overview.devicesHint", {
            input: inputDevices.length,
            output: outputDevices.length,
          })}
        />
        <StatTile
          label={t("overview.applications")}
          value={formatCount(snap?.processes.length ?? 0, lang)}
          hint={t("overview.appsHint", { count: outputting })}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ContentSurface
          title={t("overview.systemOutput")}
          description={t("overview.systemOutputDesc")}
          actions={
            snap?.capabilities.master_volume ? (
              <StatusBadge tone="good">{t("overview.controllable")}</StatusBadge>
            ) : (
              <StatusBadge tone="warn">{t("overview.readOnly")}</StatusBadge>
            )
          }
        >
          {snap?.master_volume == null ? (
            <EmptyState
              icon={<Volume2 size={22} />}
              title={t("overview.masterUnavailable")}
              hint={t("overview.masterUnavailableHint")}
            />
          ) : (
            <div className="space-y-3">
              <div className="flex items-center gap-3">
                <EuterpeButton
                  variant="secondary"
                  onClick={() => {
                    void action.run(() => api.setMasterMute(!(snap.master_muted ?? false)));
                  }}
                >
                  {snap.master_muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
                  {snap.master_muted ? t("common.unmute") : t("common.mute")}
                </EuterpeButton>
                <VolumeSlider
                  value={masterVolume}
                  disabled={snap.master_muted ?? false}
                  onChange={(next) => {
                    setMasterVolume(next);
                    void api.setMasterVolume(next).catch(() => snapshot.reload());
                  }}
                />
                <span className="w-12 shrink-0 text-right font-mono text-xs text-content-secondary">
                  {formatPercent(masterVolume, t("common.na"))}
                </span>
              </div>
              <div className="flex items-center justify-between text-xs text-content-secondary">
                <span>{t("overview.muted")}</span>
                <EuterpeSwitch
                  label={t("overview.masterMute")}
                  checked={snap.master_muted ?? false}
                  onChange={(next) => {
                    void action.run(() => api.setMasterMute(next));
                  }}
                />
              </div>
            </div>
          )}
        </ContentSurface>

        <ContentSurface
          title={t("overview.hostingConnection")}
          description={t("overview.hostingConnectionDesc")}
          actions={
            hosting.data?.enabled ? (
              <StatusBadge tone="good">{t("overview.hosting")}</StatusBadge>
            ) : (
              <StatusBadge tone="neutral">{t("overview.off")}</StatusBadge>
            )
          }
        >
          <div className="space-y-3">
            <div className="flex items-center gap-2 text-xs text-content-secondary">
              <Network size={14} className="text-content-muted" />
              <span className="text-content-muted">{t("overview.listeningOn")}</span>
              <span className="font-mono">{hosting.data?.address ?? "—"}</span>
            </div>
            <div className="flex items-center gap-2 text-xs text-content-secondary">
              <MonitorSpeaker size={14} className="text-content-muted" />
              <span className="text-content-muted">{t("overview.peersDiscovered")}</span>
              <span className="font-mono">{hosting.data?.peers.length ?? 0}</span>
            </div>
            <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
              {peer.data?.connected && peer.data.peer ? (
                <div className="flex items-center justify-between text-xs">
                  <span className="text-content-secondary">{t("overview.connectedPeer")}</span>
                  <span className="font-mono text-accent">
                    {peer.data.peer.device_name} · {peer.data.peer.platform}
                  </span>
                </div>
              ) : (
                <span className="text-xs text-content-muted">{t("overview.noOutbound")}</span>
              )}
            </div>
          </div>
        </ContentSurface>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ContentSurface title={t("overview.activity")} description={t("overview.activityDesc")}>
          <div className="grid grid-cols-2 gap-3">
            <StatTile label={t("overview.uptime")} value={formatUptime(diagnostics.data?.uptime_ms ?? 0)} />
            <StatTile
              label={t("overview.snapshots")}
              value={formatCount(diagnostics.data?.snapshots_taken ?? 0, lang)}
            />
            <StatTile
              label={t("overview.remoteCommands")}
              value={formatCount(diagnostics.data?.remote_commands_applied ?? 0, lang)}
              hint={t("overview.rejected", {
                count: formatCount(diagnostics.data?.remote_commands_rejected ?? 0, lang),
              })}
            />
            <StatTile
              label={t("overview.controlFrames")}
              value={formatCount(diagnostics.data?.control_frames_in ?? 0, lang)}
              hint={t("overview.out", {
                count: formatCount(diagnostics.data?.control_frames_out ?? 0, lang),
              })}
            />
          </div>
        </ContentSurface>

        <ContentSurface title={t("overview.backendNotes")} description={t("overview.backendNotesDesc")}>
          {snap && snap.capabilities.notes.length > 0 ? (
            <ul className="space-y-2">
              {snap.capabilities.notes.map((note) => (
                <li key={note} className="flex gap-2 text-xs text-content-secondary">
                  <Info size={13} className="mt-0.5 shrink-0 text-accent-muted" />
                  <span>{note}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-xs text-content-muted">{t("overview.noBackendNotes")}</p>
          )}
        </ContentSurface>
      </div>
    </div>
  );
}
