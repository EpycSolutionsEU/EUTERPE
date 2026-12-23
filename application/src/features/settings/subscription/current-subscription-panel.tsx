/**
 * Current subscription panel: plan, state, renewal and provider of the
 * signed-in account.
 */

import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton, StatusBadge } from "../../../ui";
import { formatDateTime } from "../../../lib/format";
import type { LoaderState } from "../../../lib/hooks";
import { useLang } from "../../../lib/i18n";
import type { Entitlements, SubscriptionView } from "../../../lib/types";

export function CurrentSubscriptionPanel({
  subscription,
  plan,
  onCancel,
  cancelError,
}: {
  subscription: LoaderState<SubscriptionView | null>;
  plan: Entitlements | null;
  onCancel: () => void;
  cancelError: string | null;
}) {
  const { t } = useTranslation();
  const lang = useLang();
  const current = subscription.data;

  return (
    <ContentSurface
      title={t("billing.subscription")}
      actions={
        current && current.provider !== "none" ? (
          <EuterpeButton variant="secondary" onClick={onCancel}>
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
      {cancelError && (
        <div className="mt-3">
          <ErrorNote message={cancelError} />
        </div>
      )}
    </ContentSurface>
  );
}
