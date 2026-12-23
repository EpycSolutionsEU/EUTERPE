/**
 * One plan card with its price, features and checkout action.
 */

import { Check } from "lucide-react";
import { useTranslation } from "react-i18next";

import { EuterpeButton, StatusBadge } from "../../../ui";
import { formatMoney } from "../../../lib/format";
import { useLang } from "../../../lib/i18n";
import type { CloudPlan } from "../../../lib/types";
import { FEATURE_KEYS } from "./feature-labels";

export function PlanCard({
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
  const { t } = useTranslation();
  const lang = useLang();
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
