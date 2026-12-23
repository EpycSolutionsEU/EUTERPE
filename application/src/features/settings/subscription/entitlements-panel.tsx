/**
 * Effective entitlements of the signed-in account.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, StatusBadge } from "../../../ui";
import type { LoaderState } from "../../../lib/hooks";
import type { Entitlements } from "../../../lib/types";
import { FEATURE_KEYS } from "./feature-labels";

export function EntitlementsPanel({ entitlements }: { entitlements: LoaderState<Entitlements> }) {
  const { t } = useTranslation();
  const plan = entitlements.data;

  return (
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
  );
}
