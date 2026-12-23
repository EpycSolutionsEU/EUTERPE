/**
 * Subscription & billing settings.
 *
 * The panel shows exactly what the central backend reports: the payment
 * provider configured for the deployment (or the honest "none"), the plans it
 * offers and — for a signed-in account — the active subscription, effective
 * entitlements and invoice history. Nothing is inferred: when no provider is
 * configured the checkout is unavailable and the panel says so.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote } from "../../ui";
import { api } from "../../lib/api";
import { useLoader } from "../../lib/hooks";
import { BillingBody } from "./subscription/billing-body";

/** The Subscription & Billing settings tab. */
export default function SubscriptionSettings() {
  const { t } = useTranslation();
  const status = useLoader(api.cloudStatus);

  if (!status.data) {
    return (
      <div className="space-y-4">
        {status.error && <ErrorNote message={status.error} />}
        {!status.error && (
          <ContentSurface title={t("billing.status")}>
            <p className="text-xs text-content-muted">{t("common.loading")}</p>
          </ContentSurface>
        )}
      </div>
    );
  }

  return <BillingBody signedIn={status.data.signedIn} />;
}
