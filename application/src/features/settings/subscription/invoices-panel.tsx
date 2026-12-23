/**
 * Invoice history of the signed-in account.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, StatusBadge } from "../../../ui";
import { formatDateTime, formatMoney } from "../../../lib/format";
import type { LoaderState } from "../../../lib/hooks";
import { useLang } from "../../../lib/i18n";
import type { InvoiceView } from "../../../lib/types";
import { INVOICE_KEYS } from "./feature-labels";

export function InvoicesPanel({ invoices }: { invoices: LoaderState<InvoiceView[]> }) {
  const { t } = useTranslation();
  const lang = useLang();

  return (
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
  );
}
