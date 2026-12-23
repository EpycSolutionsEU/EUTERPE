/**
 * Everything that is only meaningful for a signed-in account.
 */

import { LogOut, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../../../ui";
import { api } from "../../../lib/api";
import { formatDateTime } from "../../../lib/format";
import { useAction } from "../../../lib/hooks";
import type { CloudStatus, EmailTicket } from "../../../lib/types";
import { ConflictsPanel } from "./conflicts-panel";
import { DevicesPanel } from "./devices-panel";
import { InfoRow } from "./info-row";
import { ProfilePanel } from "./profile-panel";
import { SecurityPanel } from "./security-panel";
import { SessionsPanel } from "./sessions-panel";
import { SyncPanel } from "./sync-panel";

export function SignedIn({
  status,
  ticket,
  onTicket,
  onChanged,
}: {
  status: CloudStatus;
  ticket: EmailTicket | null;
  onTicket: (ticket: EmailTicket | null) => void;
  onChanged: () => void;
}) {
  const { t } = useTranslation();
  const action = useAction(onChanged);
  const account = status.account;

  return (
    <div className="space-y-4">
      <ContentSurface
        title={account?.displayName || account?.email || t("account.signIn")}
        description={account?.email}
        actions={
          <>
            <EuterpeButton
              variant="secondary"
              onClick={() => void action.run(() => api.cloudRefreshAccount())}
            >
              <RefreshCw size={14} />
              {t("account.refresh")}
            </EuterpeButton>
            <EuterpeButton
              variant="secondary"
              onClick={() => void action.run(() => api.cloudLogout())}
            >
              <LogOut size={14} />
              {t("account.signOut")}
            </EuterpeButton>
          </>
        }
      >
        <InfoRow label={t("account.email")}>
          {account?.email ?? "—"}{" "}
          {account && (
            <StatusBadge tone={account.emailVerified ? "good" : "warn"}>
              {account.emailVerified ? t("account.verified") : t("account.unverified")}
            </StatusBadge>
          )}
        </InfoRow>
        <InfoRow label={t("account.displayName")}>{account?.displayName || "—"}</InfoRow>
        <InfoRow label={t("account.memberSince")}>
          {account ? formatDateTime(account.createdAt) : "—"}
        </InfoRow>
        {action.error && (
          <div className="mt-3">
            <ErrorNote message={action.error} />
          </div>
        )}
      </ContentSurface>

      <ProfilePanel status={status} onChanged={onChanged} />
      <SecurityPanel
        status={status}
        ticket={ticket}
        onTicket={onTicket}
        onChanged={onChanged}
      />
      <SyncPanel status={status} onChanged={onChanged} />
      <ConflictsPanel onChanged={onChanged} />
      <SessionsPanel />
      <DevicesPanel />
    </div>
  );
}
