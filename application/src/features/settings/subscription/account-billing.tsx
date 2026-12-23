/**
 * Subscription, entitlements and invoices of the signed-in account.
 */

import { api } from "../../../lib/api";
import { useAction, useLoader, type LoaderState } from "../../../lib/hooks";
import type { SubscriptionView } from "../../../lib/types";
import { CurrentSubscriptionPanel } from "./current-subscription-panel";
import { EntitlementsPanel } from "./entitlements-panel";
import { InvoicesPanel } from "./invoices-panel";

export function AccountBilling({
  subscription,
  onChanged,
}: {
  subscription: LoaderState<SubscriptionView | null>;
  onChanged: () => void;
}) {
  const entitlements = useLoader(api.cloudEntitlements);
  const invoices = useLoader(api.cloudInvoices);
  const cancel = useAction(() => {
    subscription.reload();
    entitlements.reload();
    onChanged();
  });

  return (
    <div className="space-y-4">
      <CurrentSubscriptionPanel
        subscription={subscription}
        plan={entitlements.data}
        onCancel={() => void cancel.run(() => api.cloudCancelSubscription())}
        cancelError={cancel.error}
      />
      <EntitlementsPanel entitlements={entitlements} />
      <InvoicesPanel invoices={invoices} />
    </div>
  );
}
