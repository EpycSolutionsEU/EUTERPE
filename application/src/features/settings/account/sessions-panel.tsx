/**
 * Active sessions of the account.
 */

import { LogOut } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../../../ui";
import { api } from "../../../lib/api";
import { formatDateTime } from "../../../lib/format";
import { useAction, useLoader } from "../../../lib/hooks";
import { useLang } from "../../../lib/i18n";

export function SessionsPanel() {
  const { t } = useTranslation();
  const lang = useLang();
  const list = useLoader(api.cloudSessions);
  const action = useAction(() => list.reload());

  return (
    <ContentSurface
      title={t("account.sessions")}
      description={t("account.sessionsDesc")}
      actions={
        <EuterpeButton
          variant="secondary"
          onClick={() => void action.run(api.cloudRevokeOtherSessions)}
        >
          <LogOut size={14} />
          {t("account.revokeOthers")}
        </EuterpeButton>
      }
    >
      {action.error && <ErrorNote message={action.error} />}
      {list.error && <ErrorNote message={list.error} />}
      {list.data && list.data.sessions.length > 0 ? (
        <div className="divide-y divide-surface-line">
          {list.data.sessions.map((session) => (
            <div key={session.id} className="flex items-center justify-between gap-3 py-2">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="truncate text-xs font-medium text-content">
                    {session.deviceName || session.deviceId}
                  </span>
                  {session.current && <StatusBadge tone="accent">{t("account.thisDevice")}</StatusBadge>}
                </div>
                <div className="text-[11px] text-content-muted">
                  {session.platform} ·{" "}
                  {t("account.lastSeen", { time: formatDateTime(session.lastSeenAt, lang) })}
                </div>
              </div>
              {!session.current && (
                <EuterpeButton
                  variant="secondary"
                  onClick={() => void action.run(() => api.cloudRevokeSession(session.id))}
                >
                  {t("account.revoke")}
                </EuterpeButton>
              )}
            </div>
          ))}
        </div>
      ) : (
        <p className="text-[11px] text-content-muted">
          {list.data ? t("account.noSessions") : t("common.loading")}
        </p>
      )}
    </ContentSurface>
  );
}
