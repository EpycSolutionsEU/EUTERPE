/**
 * Unresolved sync conflicts, each resolvable per key.
 */

import { useTranslation } from "react-i18next";

import { ContentSurface, ErrorNote, EuterpeButton } from "../../../ui";
import { api } from "../../../lib/api";
import { useAction, useLoader } from "../../../lib/hooks";

export function ConflictsPanel({ onChanged }: { onChanged: () => void }) {
  const { t } = useTranslation();
  const conflicts = useLoader(api.cloudConflicts);
  const action = useAction(() => {
    conflicts.reload();
    onChanged();
  });

  if (!conflicts.data || conflicts.data.length === 0) return null;

  return (
    <ContentSurface title={t("account.conflictsTitle")} description={t("account.conflictsHint")}>
      <div className="space-y-2">
        {conflicts.data.map((conflict) => (
          <div
            key={conflict.key}
            className="flex items-center justify-between gap-3 rounded-md border border-surface-line bg-surface-overlay px-3 py-2"
          >
            <span className="truncate font-mono text-[11px] text-content-secondary">{conflict.key}</span>
            <div className="flex shrink-0 items-center gap-2">
              <EuterpeButton
                variant="secondary"
                onClick={() =>
                  void action.run(() => api.cloudResolveConflict(conflict.key, true))
                }
              >
                {t("account.useServer")}
              </EuterpeButton>
              <EuterpeButton
                variant="secondary"
                onClick={() =>
                  void action.run(() => api.cloudResolveConflict(conflict.key, false))
                }
              >
                {t("account.keepLocal")}
              </EuterpeButton>
            </div>
          </div>
        ))}
        {action.error && <ErrorNote message={action.error} />}
      </div>
    </ContentSurface>
  );
}
