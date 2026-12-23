/**
 * Audio Routing: assign each mixer channel to one or more output destinations.
 *
 * Route assignments are stored with the channel and preserved across restarts.
 * They are consumed by the streaming engine; this view always reflects the
 * persisted state rather than an optimistic copy.
 */

import { Waypoints } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, EmptyState, ErrorNote, StatusBadge } from "../../ui";
import { api } from "../../lib/api";
import { channelKey, channelKindKey } from "../../lib/format";
import { useAction, useLoader } from "../../lib/hooks";
import type { ChannelCommand } from "../../lib/types";

export default function RoutingSection() {
  const { t } = useTranslation();
  const channels = useLoader(api.channels, 2500);
  const snapshot = useLoader(api.refreshSnapshot, 1500);
  const action = useAction(channels.reload);

  const list = channels.data ?? [];
  const destinations = (snapshot.data?.devices ?? []).filter((d) => d.direction === "output");

  const toggleRoute = (routes: string[], id: string, enabled: boolean) => {
    const next = enabled ? [...new Set([...routes, id])] : routes.filter((r) => r !== id);
    return next;
  };

  const apply = (channelIndex: number, routes: string[]) => {
    const channel = list[channelIndex];
    if (!channel) return;
    const command: ChannelCommand = { op: "set_routes", routes };
    void action.run(() => api.applyChannelCommand(channel.id, command));
  };

  return (
    <div className="space-y-4">
      {channels.error && <ErrorNote message={channels.error} />}
      {action.error && <ErrorNote message={action.error} />}

      <ContentSurface
        title={t("routing.title")}
        description={t("routing.desc")}
        actions={<StatusBadge tone="neutral">{t("routing.destinations", { count: destinations.length })}</StatusBadge>}
      >
        {list.length === 0 ? (
          <EmptyState icon={<Waypoints size={22} />} title={t("routing.noChannels")} />
        ) : destinations.length === 0 ? (
          <EmptyState
            icon={<Waypoints size={22} />}
            title={t("routing.noDestinations")}
            hint={t("routing.noDestinationsHint")}
          />
        ) : (
          <div className="space-y-3">
            {list.map((channel, index) => (
              <div
                key={channelKey(channel.id)}
                className="rounded-md border border-surface-line bg-surface-overlay p-3"
              >
                <div className="mb-2 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="truncate text-xs font-medium text-content">{channel.name}</div>
                    <div className="text-[11px] text-content-muted">{t(channelKindKey(channel.id))}</div>
                  </div>
                  <span className="font-mono text-[11px] text-content-muted">
                    {channel.routes.length === 1
                      ? t("routing.routesOne", { count: channel.routes.length })
                      : t("routing.routesMany", { count: channel.routes.length })}
                  </span>
                </div>
                <div className="flex flex-wrap gap-2">
                  {destinations.map((device) => {
                    const checked = channel.routes.includes(device.id);
                    return (
                      <label
                        key={device.id}
                        className={`no-drag flex cursor-pointer items-center gap-2 rounded-md border px-2.5 py-1 text-[11px] transition-colors ${
                          checked
                            ? "border-accent/50 bg-accent/10 text-accent"
                            : "border-surface-line text-content-secondary hover:bg-surface-raised"
                        }`}
                      >
                        <input
                          type="checkbox"
                          className="accent-accent"
                          checked={checked}
                          onChange={(event) => {
                            apply(index, toggleRoute(channel.routes, device.id, event.target.checked));
                          }}
                        />
                        {device.name}
                      </label>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        )}
      </ContentSurface>
    </div>
  );
}
