/**
 * Account settings: the connection to the self-hostable backend, sign-in and
 * registration, profile and security, cloud sync and the sessions/devices of
 * the signed-in account.
 *
 * Every value shown here comes from the backend or from the locally persisted
 * configuration. Nothing is invented: when no backend is configured the panel
 * says so, and the local audio features keep working without an account.
 */

import { Check, LogOut, RefreshCw } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";

import {
  ContentSurface,
  ErrorNote,
  EuterpeButton,
  EuterpeInput,
  EuterpeSwitch,
  StatusBadge,
} from "../components/euterpe";
import { api } from "../lib/api";
import { formatDateTime } from "../lib/format";
import { useAction, useLoader } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type { CloudStatus, EmailTicket } from "../lib/types";

/** A labelled text input used across the account forms. */
function Field({
  id,
  label,
  value,
  onChange,
  type = "text",
  placeholder,
  autoComplete,
}: {
  id: string;
  label: string;
  value: string;
  onChange: (next: string) => void;
  type?: string;
  placeholder?: string;
  autoComplete?: string;
}) {
  return (
    <div>
      <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor={id}>
        {label}
      </label>
      <EuterpeInput
        id={id}
        type={type}
        value={value}
        placeholder={placeholder}
        autoComplete={autoComplete}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}

/** A read-only label/value row. */
function InfoRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-surface-line py-2 last:border-b-0">
      <span className="text-xs text-content-secondary">{label}</span>
      <span className="text-xs text-content">{children}</span>
    </div>
  );
}

/** The one-time token the backend handed back because it could not send mail. */
function TicketNote({ ticket }: { ticket: EmailTicket }) {
  const { t } = useI18n();
  return (
    <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
      <div className="text-[11px] text-content-secondary">{t("account.devTicket")}</div>
      <div className="mt-1 break-all font-mono text-[11px] text-content">{ticket.token}</div>
    </div>
  );
}

/** Backend URL plus the signed-in / configured state. */
function ConnectionPanel({
  status,
  onChanged,
}: {
  status: CloudStatus;
  onChanged: () => void;
}) {
  const { t } = useI18n();
  const [url, setUrl] = useState(status.serverUrl);
  const action = useAction(onChanged);

  useEffect(() => {
    setUrl(status.serverUrl);
  }, [status.serverUrl]);

  const unchanged = url.trim() === status.serverUrl.trim() && status.configured;

  return (
    <ContentSurface title={t("account.connection")} description={t("account.connectionDesc")}>
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <StatusBadge tone={status.configured ? "good" : "neutral"}>
            {status.configured ? t("account.configured") : t("account.notConfigured")}
          </StatusBadge>
          <StatusBadge tone={status.signedIn ? "accent" : "neutral"}>
            {status.signedIn ? t("account.signedIn") : t("account.signedOut")}
          </StatusBadge>
        </div>
        <div className="flex items-end gap-2">
          <div className="flex-1">
            <Field
              id="cloud-server"
              label={t("account.serverUrl")}
              value={url}
              onChange={setUrl}
              placeholder={t("account.serverUrlPlaceholder")}
              autoComplete="off"
            />
          </div>
          <EuterpeButton
            variant="primary"
            disabled={unchanged}
            onClick={() => void action.run(() => api.setCloudServer(url.trim()))}
          >
            <Check size={14} />
            {t("account.saveServer")}
          </EuterpeButton>
        </div>
        {!status.configured && (
          <p className="max-w-prose text-[11px] text-content-muted">{t("account.localOnlyHint")}</p>
        )}
        {action.error && <ErrorNote message={action.error} />}
      </div>
    </ContentSurface>
  );
}

/** Sign-in / registration plus the password-reset flow. */
function AuthPanel({
  onChanged,
  onTicket,
}: {
  onChanged: () => void;
  onTicket: (ticket: EmailTicket | null) => void;
}) {
  const { t } = useI18n();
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

/** Display name and e-mail address of the account. */
function ProfilePanel({ status, onChanged }: { status: CloudStatus; onChanged: () => void }) {
  const { t } = useI18n();
  const account = status.account;
  const [displayName, setDisplayName] = useState(account?.displayName ?? "");
  const [email, setEmail] = useState(account?.email ?? "");
  const action = useAction(onChanged);

  useEffect(() => {
    setDisplayName(account?.displayName ?? "");
    setEmail(account?.email ?? "");
  }, [account?.displayName, account?.email]);

  return (
    <ContentSurface title={t("account.profile")} description={t("account.profileDesc")}>
      <div className="space-y-3">
        <div className="flex items-center gap-2">
          <StatusBadge tone={account?.emailVerified ? "good" : "warn"}>
            {account?.emailVerified ? t("account.verified") : t("account.unverified")}
          </StatusBadge>
        </div>
        <Field
          id="profile-name"
          label={t("account.displayName")}
          value={displayName}
          onChange={setDisplayName}
          autoComplete="name"
        />
        <Field
          id="profile-email"
          label={t("account.email")}
          type="email"
          value={email}
          onChange={setEmail}
          autoComplete="email"
        />
        <EuterpeButton
          variant="primary"
          onClick={() =>
            void action.run(() =>
              api.cloudUpdateProfile(displayName.trim() || null, email.trim() || null),
            )
          }
        >
          <Check size={14} />
          {t("account.saveProfile")}
        </EuterpeButton>
        {action.error && <ErrorNote message={action.error} />}
      </div>
    </ContentSurface>
  );
}

/** E-mail verification and password change. */
function SecurityPanel({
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
  const { t } = useI18n();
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

/** Enable cloud sync, run it and show the counters. */
function SyncPanel({ status, onChanged }: { status: CloudStatus; onChanged: () => void }) {
  const { t } = useI18n();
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

/** Unresolved sync conflicts, each resolvable per key. */
function ConflictsPanel({ onChanged }: { onChanged: () => void }) {
  const { t } = useI18n();
  const conflicts = useLoader(api.cloudConflicts);
  const action = useAction(() => {
    conflicts.reload();
    onChanged();
  });

  if (!conflicts.data || conflicts.data.length === 0) return null;

  return (
    <ContentSurface title={t("account.conflictsTitle")} description={t("account.conflictsHint")}>
      <div className="space-y-2">
        {conflicts.data.map((conflict) => (
          <div
            key={conflict.key}
            className="flex items-center justify-between gap-3 rounded-md border border-surface-line bg-surface-overlay px-3 py-2"
          >
            <span className="truncate font-mono text-[11px] text-content-secondary">{conflict.key}</span>
            <div className="flex shrink-0 items-center gap-2">
              <EuterpeButton
                variant="secondary"
                onClick={() =>
                  void action.run(() => api.cloudResolveConflict(conflict.key, true))
                }
              >
                {t("account.useServer")}
              </EuterpeButton>
              <EuterpeButton
                variant="secondary"
                onClick={() =>
                  void action.run(() => api.cloudResolveConflict(conflict.key, false))
                }
              >
                {t("account.keepLocal")}
              </EuterpeButton>
            </div>
          </div>
        ))}
        {action.error && <ErrorNote message={action.error} />}
      </div>
    </ContentSurface>
  );
}

/** Active sessions of the account. */
function SessionsPanel() {
  const { t, lang } = useI18n();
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

/** Devices that signed in to the account. */
function DevicesPanel() {
  const { t, lang } = useI18n();
  const list = useLoader(api.cloudDevices);
  const action = useAction(() => list.reload());

  return (
    <ContentSurface title={t("account.devices")} description={t("account.devicesDesc")}>
      {action.error && <ErrorNote message={action.error} />}
      {list.error && <ErrorNote message={list.error} />}
      {list.data && list.data.length > 0 ? (
        <div className="divide-y divide-surface-line">
          {list.data.map((device) => (
            <div key={device.deviceId} className="flex items-center justify-between gap-3 py-2">
              <div className="min-w-0">
                <div className="truncate text-xs font-medium text-content">{device.name}</div>
                <div className="text-[11px] text-content-muted">
                  {device.platform} ·{" "}
                  {t("account.lastSeen", { time: formatDateTime(device.lastSeenAt, lang) })}
                </div>
              </div>
              <EuterpeButton
                variant="secondary"
                onClick={() => void action.run(() => api.cloudRevokeDevice(device.deviceId))}
              >
                {t("account.revoke")}
              </EuterpeButton>
            </div>
          ))}
        </div>
      ) : (
        <p className="text-[11px] text-content-muted">
          {list.data ? t("account.noDevices") : t("common.loading")}
        </p>
      )}
    </ContentSurface>
  );
}

/** Everything that is only meaningful for a signed-in account. */
function SignedIn({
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
  const { t } = useI18n();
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

/** The Account settings tab. */
export default function AccountSettings() {
  const { t } = useI18n();
  const status = useLoader(api.cloudStatus);
  const [ticket, setTicket] = useState<EmailTicket | null>(null);

  if (!status.data) {
    return (
      <div className="space-y-4">
        {status.error && <ErrorNote message={status.error} />}
        {!status.error && (
          <ContentSurface title={t("account.connection")}>
            <p className="text-xs text-content-muted">{t("common.loading")}</p>
          </ContentSurface>
        )}
      </div>
    );
  }

  const data = status.data;

  return (
    <div className="space-y-4">
      {status.error && <ErrorNote message={status.error} />}
      <ConnectionPanel status={data} onChanged={status.reload} />
      {data.signedIn ? (
        <SignedIn
          status={data}
          ticket={ticket}
          onTicket={setTicket}
          onChanged={status.reload}
        />
      ) : (
        data.configured && <AuthPanel onChanged={status.reload} onTicket={setTicket} />
      )}
    </div>
  );
}
