/**
 * Devices that signed in to the account.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton } from "../../../ui";
import { api } from "../../../lib/api";
import { formatDateTime } from "../../../lib/format";
import { useAction, useLoader } from "../../../lib/hooks";
import { useLang } from "../../../lib/i18n";

export function DevicesPanel() {
  const { t } = useTranslation();
  const lang = useLang();
  const list = useLoader(api.cloudDevices);
  const action = useAction(() => list.reload());

  return (
    <ContentSurface title={t("account.devices")} description={t("account.devicesDesc")}>
      {action.error && <ErrorNote message={action.error} />}
      {list.error && <ErrorNote message={list.error} />}
      {list.data && list.data.length > 0 ? (
        <div className="divide-y divide-surface-line">
          {list.data.map((device) => (
            <div key={device.deviceId} className="flex items-center justify-between gap-3 py-2">
              <div className="min-w-0">
                <div className="truncate text-xs font-medium text-content">{device.name}</div>
                <div className="text-[11px] text-content-muted">
                  {device.platform} ·{" "}
                  {t("account.lastSeen", { time: formatDateTime(device.lastSeenAt, lang) })}
                </div>
              </div>
              <EuterpeButton
                variant="secondary"
                onClick={() => void action.run(() => api.cloudRevokeDevice(device.deviceId))}
              >
                {t("account.revoke")}
              </EuterpeButton>
            </div>
          ))}
        </div>
      ) : (
        <p className="text-[11px] text-content-muted">
          {list.data ? t("account.noDevices") : t("common.loading")}
        </p>
      )}
    </ContentSurface>
  );
}
