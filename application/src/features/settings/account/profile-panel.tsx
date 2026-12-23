/**
 * Display name and e-mail address of the account.
 */

import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction } from "../../../lib/hooks";
import type { CloudStatus } from "../../../lib/types";
import { Field } from "./field";

export function ProfilePanel({ status, onChanged }: { status: CloudStatus; onChanged: () => void }) {
  const { t } = useTranslation();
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
