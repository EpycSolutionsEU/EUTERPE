/**
 * The central backend endpoint plus the signed-in state.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, StatusBadge } from "../../../ui";
import type { CloudStatus } from "../../../lib/types";
import { InfoRow } from "./info-row";

export function ConnectionPanel({ status }: { status: CloudStatus }) {
  const { t } = useTranslation();
  return (
    <ContentSurface title={t("account.connection")} description={t("account.connectionDesc")}>
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <StatusBadge tone={status.signedIn ? "accent" : "neutral"}>
            {status.signedIn ? t("account.signedIn") : t("account.signedOut")}
          </StatusBadge>
        </div>
        <InfoRow label={t("account.serverUrl")}>
          <span className="break-all font-mono text-[11px]">{status.serverUrl}</span>
        </InfoRow>
      </div>
    </ContentSurface>
  );
}
