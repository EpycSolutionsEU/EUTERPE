/**
 * E-mail verification and password change.
 */

import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction } from "../../../lib/hooks";
import type { CloudStatus, EmailTicket } from "../../../lib/types";
import { Field } from "./field";
import { TicketNote } from "./ticket-note";

export function SecurityPanel({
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
  const [token, setToken] = useState("");
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const verify = useAction(onChanged);
  const password = useAction();

  const verified = status.account?.emailVerified ?? false;

  const resend = () => {
    void verify.run(async () => {
      const requested = await api.cloudRequestVerification();
      onTicket(requested.ticket);
    });
  };

  return (
    <ContentSurface title={t("account.changePassword")}>
      <div className="space-y-4">
        {!verified && (
          <div className="space-y-3 rounded-md border border-surface-line bg-surface-overlay p-3">
            <div className="flex items-center gap-2">
              <EuterpeButton variant="secondary" onClick={resend}>
                {t("account.resendVerification")}
              </EuterpeButton>
              <span className="text-[11px] text-content-muted">{t("account.unverified")}</span>
            </div>
            {ticket && <TicketNote ticket={ticket} />}
            <Field
              id="verify-token"
              label={t("account.token")}
              value={token}
              onChange={setToken}
              placeholder={t("account.tokenPlaceholder")}
              autoComplete="one-time-code"
            />
            <EuterpeButton
              variant="primary"
              disabled={!token}
              onClick={() => void verify.run(() => api.cloudVerifyEmail(token.trim()))}
            >
              {t("account.verifyAction")}
            </EuterpeButton>
          </div>
        )}

        <div className="space-y-3">
          <Field
            id="pw-current"
            label={t("account.currentPassword")}
            type="password"
            value={current}
            onChange={setCurrent}
            autoComplete="current-password"
          />
          <Field
            id="pw-next"
            label={t("account.newPassword")}
            type="password"
            value={next}
            onChange={setNext}
            autoComplete="new-password"
          />
          <EuterpeButton
            variant="primary"
            disabled={!current || !next}
            onClick={() =>
              void password.run(async () => {
                await api.cloudChangePassword(current, next);
                setCurrent("");
                setNext("");
              })
            }
          >
            {t("account.changePasswordAction")}
          </EuterpeButton>
        </div>

        {verify.error && <ErrorNote message={verify.error} />}
        {password.error && <ErrorNote message={password.error} />}
      </div>
    </ContentSurface>
  );
}
