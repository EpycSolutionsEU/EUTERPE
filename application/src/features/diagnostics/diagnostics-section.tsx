/**
 * Diagnostics: live counters, backend capabilities and advertised limitations.
 * Everything on this page is reported by the running process.
 */

import { Activity, Check, X } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, StatTile, StatusBadge } from "../../ui";
import { api } from "../../lib/api";
import { formatCount, formatUptime } from "../../lib/format";
import { useLoader } from "../../lib/hooks";
import { useLang } from "../../lib/i18n";
import type { Capabilities } from "../../lib/types";

const CAPABILITY_KEYS: Array<keyof Capabilities> = [
  "master_volume",
  "device_volume",
  "device_mute",
  "default_device_switch",
  "wireless_connect",
  "process_enumeration",
  "per_process_volume",
  "per_process_mute",
  "volume_boost",
  "per_process_routing",
  "process_activation",
  "input_metering",
  "output_metering",
];

export default function DiagnosticsSection() {
  const { t } = useTranslation();
  const lang = useLang();
  const diagnostics = useLoader(api.diagnostics, 1500);
  const capabilities = useLoader(api.capabilities);
  const info = useLoader(api.appInfo);

  const report = diagnostics.data;
  const caps = capabilities.data;

  return (
    <div className="space-y-4">
      {diagnostics.error && <ErrorNote message={diagnostics.error} />}

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatTile label={t("diagnostics.uptime")} value={formatUptime(report?.uptime_ms ?? 0)} />
        <StatTile
          label={t("diagnostics.snapshotsTaken")}
          value={formatCount(report?.snapshots_taken ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.remoteCommands")}
          value={formatCount(report?.remote_commands_applied ?? 0, lang)}
          hint={t("diagnostics.rejected", {
            count: formatCount(report?.remote_commands_rejected ?? 0, lang),
          })}
        />
        <StatTile
          label={t("diagnostics.backendErrors")}
          value={formatCount(report?.backend_errors ?? 0, lang)}
          hint={report && report.backend_errors > 0 ? t("diagnostics.checkPermissions") : undefined}
        />
        <StatTile
          label={t("diagnostics.controlFramesIn")}
          value={formatCount(report?.control_frames_in ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.controlFramesOut")}
          value={formatCount(report?.control_frames_out ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.audioPacketsIn")}
          value={formatCount(report?.audio_packets_in ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.audioPacketsOut")}
          value={formatCount(report?.audio_packets_out ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.audioPacketsLost")}
          value={formatCount(report?.audio_packets_lost ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.outOfOrder")}
          value={formatCount(report?.audio_packets_out_of_order ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.meterStreams")}
          value={formatCount(report?.meter_streams_opened ?? 0, lang)}
        />
        <StatTile
          label={t("diagnostics.version")}
          value={info.data?.version ?? "—"}
          hint={info.data?.platform}
        />
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <ContentSurface
          title={t("diagnostics.capabilities")}
          description={
            caps
              ? t("diagnostics.capabilitiesDesc", { backend: caps.backend, version: caps.version })
              : t("common.loading")
          }
          actions={<Activity size={16} className="text-content-muted" />}
        >
          <ul className="space-y-1.5">
            {CAPABILITY_KEYS.map((key) => {
              const supported = caps ? Boolean(caps[key]) : false;
              return (
                <li key={key} className="flex items-center justify-between text-xs">
                  <span className="text-content-secondary">{t(`cap.${key}`)}</span>
                  {supported ? (
                    <span className="flex items-center gap-1 text-signal-good">
                      <Check size={13} />
                      {t("diagnostics.supported")}
                    </span>
                  ) : (
                    <span className="flex items-center gap-1 text-content-muted">
                      <X size={13} />
                      {t("diagnostics.unavailable")}
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        </ContentSurface>

        <ContentSurface
          title={t("diagnostics.limitations")}
          description={t("diagnostics.limitationsDesc")}
        >
          {caps && caps.notes.length > 0 ? (
            <ul className="space-y-2">
              {caps.notes.map((note) => (
                <li
                  key={note}
                  className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2 text-xs text-content-secondary"
                >
                  {note}
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-xs text-content-muted">{t("diagnostics.noLimitations")}</p>
          )}
          <div className="mt-3">
            <StatusBadge tone="neutral">
              {t("diagnostics.deviceId")}: <span className="font-mono">{info.data?.deviceId ?? "—"}</span>
            </StatusBadge>
          </div>
        </ContentSurface>
      </div>
    </div>
  );
}
