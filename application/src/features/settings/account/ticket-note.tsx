/**
 * The one-time token the backend handed back because it could not send mail.
 */

import { useTranslation } from "react-i18next";

import type { EmailTicket } from "../../../lib/types";

export function TicketNote({ ticket }: { ticket: EmailTicket }) {
  const { t } = useTranslation();
  return (
    <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
      <div className="text-[11px] text-content-secondary">{t("account.devTicket")}</div>
      <div className="mt-1 break-all font-mono text-[11px] text-content">{ticket.token}</div>
    </div>
  );
}
