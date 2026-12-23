/**
 * Account settings: the connection to the central EUTERPE backend, sign-in and
 * registration, profile and security, cloud sync and the sessions/devices of
 * the signed-in account.
 *
 * Account, sync, subscription and entitlement data are mandatory backend
 * features: they always run through the central backend, never through a local
 * stand-in. Every value shown here comes from the backend or from the locally
 * persisted configuration. Local audio features keep working without an
 * account; backend-backed features report a connection or error status when the
 * backend is unreachable.
 */

import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote } from "../../ui";
import { api } from "../../lib/api";
import { useLoader } from "../../lib/hooks";
import type { EmailTicket } from "../../lib/types";
import { AuthPanel } from "./account/auth-panel";
import { ConnectionPanel } from "./account/connection-panel";
import { SignedIn } from "./account/signed-in";

/** The Account settings tab. */
export default function AccountSettings() {
  const { t } = useTranslation();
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
      <ConnectionPanel status={data} />
      {data.signedIn ? (
        <SignedIn
          status={data}
          ticket={ticket}
          onTicket={setTicket}
          onChanged={status.reload}
        />
      ) : (
        <AuthPanel onChanged={status.reload} onTicket={setTicket} />
      )}
    </div>
  );
}
