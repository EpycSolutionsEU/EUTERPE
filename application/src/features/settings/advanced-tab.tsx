/**
 * Advanced tab: read-only diagnostics — device id, backend, version and notes.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, StatTile, StatusBadge } from "../../ui";
import type { LoaderState } from "../../lib/hooks";
import type { AppInfo, Capabilities, Config } from "../../lib/types";

export function AdvancedTab({
  capabilities,
  config,
  info,
}: {
  capabilities: LoaderState<Capabilities>;
  config: LoaderState<Config>;
  info: LoaderState<AppInfo>;
}) {
  const { t } = useTranslation();

  const data = config.data;
  const caps = capabilities.data;

  return (
    <div className="space-y-4">
      {capabilities.error && <ErrorNote message={capabilities.error} />}
      <ContentSurface title={t("settings.advanced")} description={t("settings.advancedDesc")}>
        <div className="space-y-4">
          <div>
            <div className="stat-label mb-1">{t("settings.deviceId")}</div>
            <StatusBadge tone="neutral">
              <span className="font-mono">{data?.device_id ?? "—"}</span>
            </StatusBadge>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <StatTile label={t("settings.backend")} value={info.data?.backend ?? caps?.backend ?? "—"} />
            <StatTile
              label={t("settings.version")}
              value={<span className="font-mono">{info.data?.version ?? caps?.version ?? "—"}</span>}
            />
          </div>
          <div>
            <div className="stat-label mb-1">{t("settings.notes")}</div>
            {caps && caps.notes.length > 0 ? (
              <ul className="space-y-1">
                {caps.notes.map((note) => (
                  <li key={note} className="text-[11px] text-content-muted">
                    {note}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-[11px] text-content-muted">{t("settings.noNotes")}</p>
            )}
          </div>
        </div>
      </ContentSurface>
    </div>
  );
}
