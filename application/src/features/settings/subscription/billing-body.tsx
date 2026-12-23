/**
 * Provider status, plans and — when signed in — the account's own billing.
 */

import { RefreshCw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction, useLoader } from "../../../lib/hooks";
import { AccountBilling } from "./account-billing";
import { PlanCard } from "./plan-card";

export function BillingBody({ signedIn }: { signedIn: boolean }) {
  const { t } = useTranslation();
  const billing = useLoader(api.cloudBillingStatus);
  const plans = useLoader(api.cloudPlans);
  // The subscription is only meaningful for a signed-in account. The component
  // remounts per tab switch, so `signedIn` is stable for its lifetime.
  const subscription = useLoader(() =>
    signedIn ? api.cloudSubscription() : Promise.resolve(null),
  );
  const [message, setMessage] = useState<string | null>(null);
  const checkout = useAction();

  const provider = billing.data;
  const canCheckout = (provider?.checkoutAvailable ?? false) && signedIn;
  const currentPlanId = subscription.data?.planId;

  const choosePlan = (planId: string) => {
    setMessage(null);
    void checkout.run(async () => {
      const response = await api.cloudCheckout(
        planId,
        "euterpe://billing/checkout-complete",
        "euterpe://billing/checkout-cancelled",
      );
      await api.openExternal(response.url);
      setMessage(t("billing.checkoutOpened"));
    });
  };

  return (
    <div className="space-y-4">
      <ContentSurface title={t("billing.status")} description={t("billing.statusDesc")}>
        <div className="space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <StatusBadge tone={provider?.providerConfigured ? "good" : "warn"}>
              {provider
                ? provider.provider === "none"
                  ? t("billing.none")
                  : provider.provider
                : "—"}
            </StatusBadge>
            <StatusBadge tone={provider?.checkoutAvailable ? "good" : "neutral"}>
              {provider?.checkoutAvailable
                ? t("billing.checkoutAvailable")
                : t("billing.checkoutUnavailable")}
            </StatusBadge>
          </div>
          {provider?.note && <p className="max-w-prose text-[11px] text-content-muted">{provider.note}</p>}
          {billing.error && <ErrorNote message={billing.error} />}
        </div>
      </ContentSurface>

      <ContentSurface
        title={t("billing.plans")}
        description={t("billing.plansDesc")}
        actions={
          <EuterpeButton
            variant="secondary"
            onClick={() => {
              plans.reload();
              billing.reload();
            }}
          >
            <RefreshCw size={14} />
            {t("common.refresh")}
          </EuterpeButton>
        }
      >
        <div className="space-y-3">
          {checkout.error && <ErrorNote message={checkout.error} />}
          {message && <p className="text-[11px] text-signal-good">{message}</p>}
          {!signedIn && provider?.checkoutAvailable && (
            <p className="text-[11px] text-content-muted">{t("billing.signInToSubscribe")}</p>
          )}
          {plans.error ? (
            <ErrorNote message={plans.error} />
          ) : plans.data && plans.data.length > 0 ? (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {plans.data.map((plan) => (
                <PlanCard
                  key={plan.id}
                  plan={plan}
                  current={plan.id === currentPlanId}
                  canCheckout={canCheckout}
                  onChoose={() => choosePlan(plan.id)}
                />
              ))}
            </div>
          ) : (
            <p className="text-[11px] text-content-muted">
              {plans.data ? t("billing.noPlans") : t("common.loading")}
            </p>
          )}
        </div>
      </ContentSurface>

      {signedIn ? (
        <AccountBilling subscription={subscription} onChanged={subscription.reload} />
      ) : (
        <p className="text-[11px] text-content-muted">{t("billing.notSignedIn")}</p>
      )}
    </div>
  );
}
