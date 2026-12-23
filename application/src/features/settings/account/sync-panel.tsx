/**
 * Enable cloud sync, run it and show the counters.
 */

import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, EuterpeSwitch } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction } from "../../../lib/hooks";
import type { CloudStatus } from "../../../lib/types";

export function SyncPanel({ status, onChanged }: { status: CloudStatus; onChanged: () => void }) {
  const { t } = useTranslation();
  const action = useAction(onChanged);
  const [summary, setSummary] = useState<string | null>(null);

  const syncNow = () => {
    setSummary(null);
    void action.run(async () => {
      const result = await api.cloudSyncNow();
      setSummary(
        t("account.syncSummary", {
          pulled: result.pulled,
          pushed: result.pushed,
          conflicts: result.conflicts,
        }),
      );
    });
  };

  return (
    <ContentSurface title={t("account.sync")} description={t("account.syncDesc")}>
      <div className="space-y-3">
        <div className="flex items-center justify-between gap-4 py-1">
          <span className="text-xs text-content">{t("account.syncEnabled")}</span>
          <EuterpeSwitch
            label={t("account.syncEnabled")}
            checked={status.syncEnabled}
            onChange={(next) => void action.run(() => api.setCloudSyncEnabled(next))}
          />
        </div>
        <div className="grid grid-cols-3 gap-3">
          <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
            <div className="stat-label">{t("account.pending")}</div>
            <div className="stat-value mt-0.5">{status.pending}</div>
          </div>
          <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
            <div className="stat-label">{t("account.conflicts")}</div>
            <div className="stat-value mt-0.5">{status.conflicts}</div>
          </div>
          <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
            <div className="stat-label">{t("account.revision")}</div>
            <div className="stat-value mt-0.5">{status.revision}</div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <EuterpeButton
            variant="primary"
            disabled={!status.syncEnabled}
            onClick={syncNow}
          >
            <RefreshCw size={14} />
            {t("account.syncNow")}
          </EuterpeButton>
          {summary && <span className="text-[11px] text-content-muted">{summary}</span>}
        </div>
        {action.error && <ErrorNote message={action.error} />}
      </div>
    </ContentSurface>
  );
}
