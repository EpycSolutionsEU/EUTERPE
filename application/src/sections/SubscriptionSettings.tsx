/**
 * Subscription & billing settings.
 *
 * The panel shows exactly what the self-hosted backend reports: the payment
 * provider configured for this deployment (or the honest "none"), the plans it
 * offers and — for a signed-in account — the active subscription, effective
 * entitlements and invoice history. Nothing is inferred: when no provider is
 * configured the checkout is unavailable and the panel says so.
 */

import { Check, RefreshCw, X } from "lucide-react";
import { useState } from "react";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../components/euterpe";
import { api } from "../lib/api";
import { formatDateTime, formatMoney } from "../lib/format";
import { useAction, useLoader, type LoaderState } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type { CloudPlan, SubscriptionView } from "../lib/types";

/** Translation keys for the feature identifiers the server can grant. */
const FEATURE_KEYS: Record<string, string> = {
  "cloud.sync": "feature.cloudSync",
  "mixer.profiles.unlimited": "feature.profilesUnlimited",
  "remote.devices.unlimited": "feature.remoteUnlimited",
  "metering.advanced": "feature.advancedMetering",
  "routing.advanced": "feature.advancedRouting",
  "billing.invoices": "feature.invoices",
};

/** Translation keys for the invoice states the server can return. */
const INVOICE_KEYS: Record<string, string> = {
  paid: "billing.invoice.paid",
  open: "billing.invoice.open",
  void: "billing.invoice.void",
  refunded: "billing.invoice.refunded",
};

/** One plan card with its price, features and checkout action. */
function PlanCard({
  plan,
  current,
  canCheckout,
  onChoose,
}: {
  plan: CloudPlan;
  current: boolean;
  canCheckout: boolean;
  onChoose: () => void;
}) {
  const { t, lang } = useI18n();
  const interval =
    plan.interval === "month" || plan.interval === "monthly"
      ? t("billing.perMonth")
      : plan.interval === "year" || plan.interval === "yearly" || plan.interval === "annual"
        ? t("billing.perYear")
        : plan.interval;
  const paid = plan.priceCents > 0;

  return (
    <div className="flex flex-col gap-3 rounded-md border border-surface-line bg-surface-overlay p-3">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="text-sm font-semibold text-content">{plan.name}</div>
          <div className="mt-0.5 text-xs text-content-secondary">
            {paid ? `${formatMoney(plan.priceCents, plan.currency, lang)} ${interval}` : t("billing.free")}
          </div>
        </div>
        {current && <StatusBadge tone="accent">{t("billing.current")}</StatusBadge>}
      </div>
      {plan.features.length > 0 && (
        <ul className="space-y-1">
          {plan.features.map((feature) => (
            <li key={feature} className="flex items-center gap-1.5 text-[11px] text-content-secondary">
              <Check size={12} className="shrink-0 text-signal-good" />
              {t(FEATURE_KEYS[feature] ?? feature)}
            </li>
          ))}
        </ul>
      )}
      {paid && (
        <EuterpeButton
          variant="primary"
          className="mt-auto"
          disabled={!canCheckout || current}
          onClick={onChoose}
        >
          {t("billing.choose")}
        </EuterpeButton>
      )}
    </div>
  );
}

/** Subscription, entitlements and invoices of the signed-in account. */
function AccountBilling({
  subscription,
  onChanged,
}: {
  subscription: LoaderState<SubscriptionView | null>;
  onChanged: () => void;
}) {
  const { t, lang } = useI18n();
  const entitlements = useLoader(api.cloudEntitlements);
  const invoices = useLoader(api.cloudInvoices);
  const cancel = useAction(() => {
    subscription.reload();
    entitlements.reload();
    onChanged();
  });

  const current = subscription.data;
  const plan = entitlements.data;

  return (
    <div className="space-y-4">
      <ContentSurface
        title={t("billing.subscription")}
        actions={
          current && current.provider !== "none" ? (
            <EuterpeButton
              variant="secondary"
              onClick={() => void cancel.run(() => api.cloudCancelSubscription())}
            >
              <X size={14} />
              {t("billing.cancel")}
            </EuterpeButton>
          ) : undefined
        }
      >
        <div className="space-y-1">
          <div className="flex items-center justify-between gap-3 border-b border-surface-line py-2">
            <span className="text-xs text-content-secondary">{t("billing.currentPlan")}</span>
            <span className="text-xs text-content">
              {current?.planName ?? plan?.planName ?? "—"}
            </span>
          </div>
          <div className="flex items-center justify-between gap-3 border-b border-surface-line py-2">
            <span className="text-xs text-content-secondary">{t("billing.state")}</span>
            <StatusBadge tone={plan?.premium ? "accent" : "neutral"}>
              {current?.status ?? plan?.status ?? "—"}
            </StatusBadge>
          </div>
          {current && (
            <div className="flex items-center justify-between gap-3 border-b border-surface-line py-2">
              <span className="text-xs text-content-secondary">
                {current.cancelAtPeriodEnd ? t("billing.cancelsAtPeriodEnd") : t("billing.renews")}
              </span>
              <span className="text-xs text-content">
                {formatDateTime(current.currentPeriodEnd, lang)}
              </span>
            </div>
          )}
          {current && (
            <div className="flex items-center justify-between gap-3 py-2">
              <span className="text-xs text-content-secondary">{t("billing.provider")}</span>
              <span className="text-xs text-content">
                {current.provider === "none" ? t("billing.none") : current.provider}
              </span>
            </div>
          )}
        </div>
        {subscription.error && (
          <div className="mt-3">
            <ErrorNote message={subscription.error} />
          </div>
        )}
        {cancel.error && (
          <div className="mt-3">
            <ErrorNote message={cancel.error} />
          </div>
        )}
      </ContentSurface>

      <ContentSurface title={t("billing.entitlements")}>
        {entitlements.error ? (
          <ErrorNote message={entitlements.error} />
        ) : plan && plan.features.length > 0 ? (
          <div className="flex flex-wrap gap-2">
            {plan.features.map((feature) => (
              <StatusBadge key={feature} tone="neutral">
                {t(FEATURE_KEYS[feature] ?? feature)}
              </StatusBadge>
            ))}
          </div>
        ) : (
          <p className="text-[11px] text-content-muted">
            {plan ? t("billing.noFeatures") : t("common.loading")}
          </p>
        )}
      </ContentSurface>

      <ContentSurface title={t("billing.invoices")} description={t("billing.invoicesDesc")}>
        {invoices.error ? (
          <ErrorNote message={invoices.error} />
        ) : invoices.data && invoices.data.length > 0 ? (
          <div className="divide-y divide-surface-line">
            {invoices.data.map((invoice) => (
              <div key={invoice.id} className="flex items-center justify-between gap-3 py-2">
                <div className="min-w-0">
                  <div className="truncate text-xs text-content">
                    {invoice.description || invoice.id}
                  </div>
                  <div className="text-[11px] text-content-muted">
                    {formatDateTime(invoice.paidAt ?? invoice.issuedAt, lang)}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <span className="font-mono text-xs text-content">
                    {formatMoney(invoice.amountCents, invoice.currency, lang)}
                  </span>
                  <StatusBadge tone={invoice.status === "paid" ? "good" : "neutral"}>
                    {INVOICE_KEYS[invoice.status] ? t(INVOICE_KEYS[invoice.status]) : invoice.status}
                  </StatusBadge>
                </div>
              </div>
            ))}
          </div>
        ) : (
          <p className="text-[11px] text-content-muted">
            {invoices.data ? t("billing.noInvoices") : t("common.loading")}
          </p>
        )}
      </ContentSurface>
    </div>
  );
}

/** Provider status, plans and — when signed in — the account's own billing. */
function BillingBody({ signedIn }: { signedIn: boolean }) {
  const { t } = useI18n();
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

/** The Subscription & Billing settings tab. */
export default function SubscriptionSettings() {
  const { t } = useI18n();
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

  if (!status.data.configured) {
    return (
      <ContentSurface title={t("billing.status")} description={t("billing.statusDesc")}>
        <StatusBadge tone="neutral">{t("billing.checkoutUnavailable")}</StatusBadge>
        <p className="mt-3 max-w-prose text-[11px] text-content-muted">{t("account.localOnlyHint")}</p>
      </ContentSurface>
    );
  }

  return <BillingBody signedIn={status.data.signedIn} />;
}
