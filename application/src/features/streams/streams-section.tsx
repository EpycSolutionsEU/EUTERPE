/**
 * Audio Streams: the low-latency audio plane.
 *
 * This build reports the plane's true state. When it is not enabled no streams
 * are shown — the view never invents traffic that is not flowing.
 */

import { AudioLines, Info } from "lucide-react";
import { useTranslation } from "react-i18next";

import { ContentSurface, EmptyState, ErrorNote, StatusBadge } from "../../ui";
import { api } from "../../lib/api";
import { useLoader } from "../../lib/hooks";

export default function StreamsSection() {
  const { t } = useTranslation();
  const streams = useLoader(api.streams, 4000);
  const data = streams.data;

  return (
    <div className="space-y-4">
      {streams.error && <ErrorNote message={streams.error} />}

      <ContentSurface
        title={t("streams.title")}
        description={t("streams.desc")}
        actions={
          data ? (
            <StatusBadge tone={data.planeEnabled ? "good" : "warn"}>
              {data.planeEnabled ? t("streams.enabled") : t("streams.disabled")}
            </StatusBadge>
          ) : null
        }
      >
        {data && !data.planeEnabled ? (
          <div className="space-y-3">
            <EmptyState
              icon={<AudioLines size={22} />}
              title={t("streams.noActiveStreams")}
              hint={data.note}
            />
            <div className="flex gap-2 rounded-md border border-surface-line bg-surface-overlay px-3 py-2 text-xs text-content-secondary">
              <Info size={14} className="mt-0.5 shrink-0 text-accent-muted" />
              <span>{t("streams.infoNote")}</span>
            </div>
          </div>
        ) : data && data.streams.length === 0 ? (
          <EmptyState
            icon={<AudioLines size={22} />}
            title={t("streams.noStreams")}
            hint={data.note}
          />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[520px] text-left text-xs">
              <thead className="text-[11px] uppercase tracking-wide text-content-muted">
                <tr>
                  <th className="pb-2">{t("streams.colStream")}</th>
                  <th className="pb-2">{t("streams.colDirection")}</th>
                  <th className="pb-2">{t("streams.colPeer")}</th>
                  <th className="pb-2">{t("streams.colCodec")}</th>
                  <th className="pb-2">{t("streams.colBitrate")}</th>
                  <th className="pb-2">{t("streams.colState")}</th>
                </tr>
              </thead>
              <tbody className="font-mono text-content-secondary">
                {data?.streams.map((stream) => (
                  <tr key={stream.id} className="border-t border-surface-line">
                    <td className="py-1.5">{stream.id}</td>
                    <td className="py-1.5">{stream.direction}</td>
                    <td className="py-1.5">{stream.peer}</td>
                    <td className="py-1.5">{stream.codec}</td>
                    <td className="py-1.5">{Math.round(stream.bitrate / 1000)} kbps</td>
                    <td className="py-1.5">{stream.state}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </ContentSurface>
    </div>
  );
}
