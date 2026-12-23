/**
 * Sign-in / registration plus the password-reset flow.
 */

import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction } from "../../../lib/hooks";
import type { EmailTicket } from "../../../lib/types";
import { Field } from "./field";
import { TicketNote } from "./ticket-note";

export function AuthPanel({
  onChanged,
  onTicket,
}: {
  onChanged: () => void;
  onTicket: (ticket: EmailTicket | null) => void;
}) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<"login" | "register">("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [ticket, setTicket] = useState<EmailTicket | null>(null);
  const auth = useAction(onChanged);

  const [resetOpen, setResetOpen] = useState(false);
  const [resetEmail, setResetEmail] = useState("");
  const [resetToken, setResetToken] = useState("");
  const [resetPassword, setResetPassword] = useState("");
  const [resetSent, setResetSent] = useState(false);
  const reset = useAction();

  const submit = () => {
    setTicket(null);
    onTicket(null);
    void auth.run(async () => {
      const view =
        mode === "register"
          ? await api.cloudRegister(email.trim(), password, displayName.trim() || null)
          : await api.cloudLogin(email.trim(), password);
      setTicket(view.ticket);
      // Keep the token available after this panel is replaced by the signed-in
      // view, so a registration that could not e-mail its token is still usable.
      onTicket(view.ticket);
    });
  };

  const requestReset = () => {
    void reset.run(async () => {
      const requested = await api.cloudRequestPasswordReset(resetEmail.trim());
      setResetSent(true);
      if (requested.ticket) setTicket(requested.ticket);
    });
  };

  const confirmReset = () => {
    void reset.run(async () => {
      await api.cloudConfirmPasswordReset(resetToken.trim(), resetPassword);
      setResetOpen(false);
      setResetSent(false);
      setResetToken("");
      setResetPassword("");
    });
  };

  return (
    <ContentSurface title={mode === "register" ? t("account.register") : t("account.signIn")}>
      <div className="space-y-3">
        <div className="flex items-center gap-1 rounded-lg border border-surface-line bg-surface-overlay p-1">
          {(["login", "register"] as const).map((entry) => (
            <button
              key={entry}
              type="button"
              onClick={() => setMode(entry)}
              className={`no-drag flex-1 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                mode === entry ? "bg-accent/15 text-accent" : "text-content-secondary hover:text-content"
              }`}
            >
              {entry === "login" ? t("account.signIn") : t("account.register")}
            </button>
          ))}
        </div>

        <form
          className="space-y-3"
          onSubmit={(event) => {
            event.preventDefault();
            submit();
          }}
        >
          {mode === "register" && (
            <Field
              id="reg-name"
              label={t("account.displayName")}
              value={displayName}
              onChange={setDisplayName}
              autoComplete="name"
            />
          )}
          <Field
            id="auth-email"
            label={t("account.email")}
            type="email"
            value={email}
            onChange={setEmail}
            autoComplete="email"
          />
          <Field
            id="auth-password"
            label={t("account.password")}
            type="password"
            value={password}
            onChange={setPassword}
            autoComplete={mode === "register" ? "new-password" : "current-password"}
          />
          <div className="flex items-center gap-2">
            <EuterpeButton variant="primary" type="submit" disabled={!email || !password}>
              {mode === "register" ? t("account.registerAction") : t("account.signInAction")}
            </EuterpeButton>
            <EuterpeButton
              variant="secondary"
              onClick={() => {
                setResetOpen((open) => !open);
                setResetEmail(email);
              }}
            >
              {t("account.forgot")}
            </EuterpeButton>
          </div>
        </form>

        {auth.error && <ErrorNote message={auth.error} />}
        {ticket && <TicketNote ticket={ticket} />}

        {resetOpen && (
          <div className="space-y-3 rounded-md border border-surface-line bg-surface-overlay p-3">
            <Field
              id="reset-email"
              label={t("account.email")}
              type="email"
              value={resetEmail}
              onChange={setResetEmail}
              autoComplete="email"
            />
            <div className="flex items-center gap-2">
              <EuterpeButton
                variant="secondary"
                disabled={!resetEmail}
                onClick={requestReset}
              >
                {t("account.resetAction")}
              </EuterpeButton>
            </div>
            {resetSent && (
              <>
                <p className="text-[11px] text-content-secondary">{t("account.resetRequested")}</p>
                <Field
                  id="reset-token"
                  label={t("account.token")}
                  value={resetToken}
                  onChange={setResetToken}
                  placeholder={t("account.tokenPlaceholder")}
                  autoComplete="one-time-code"
                />
                <Field
                  id="reset-password"
                  label={t("account.newPassword")}
                  type="password"
                  value={resetPassword}
                  onChange={setResetPassword}
                  autoComplete="new-password"
                />
                <EuterpeButton
                  variant="primary"
                  disabled={!resetToken || !resetPassword}
                  onClick={confirmReset}
                >
                  {t("account.resetAction")}
                </EuterpeButton>
              </>
            )}
            {reset.error && <ErrorNote message={reset.error} />}
          </div>
        )}
      </div>
    </ContentSurface>
  );
}
