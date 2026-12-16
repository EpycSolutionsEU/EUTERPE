/**
 * Small formatting helpers shared by the views. All inputs are live values
 * coming from the backend; nothing here invents data.
 */

import type { Lang } from "./i18n";
import type { ChannelId } from "./types";

/** Format a linear volume 0..1 as a percentage. */
export function formatPercent(value: number | null | undefined, na = "n/a"): string {
  if (value == null) return na;
  return `${Math.round(value * 100)}%`;
}

/** Format a duration in milliseconds as `1h 02m 03s`. */
export function formatUptime(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return "0s";
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const pad = (n: number) => n.toString().padStart(2, "0");
  if (hours > 0) return `${hours}h ${pad(minutes)}m ${pad(seconds)}s`;
  if (minutes > 0) return `${minutes}m ${pad(seconds)}s`;
  return `${seconds}s`;
}

/** The BCP-47 locale matching an application language. */
function localeOf(lang: Lang): string {
  return lang === "de" ? "de-DE" : "en-US";
}

/** Group digits with separators matching the active language. */
export function formatCount(value: number, lang: Lang = "en"): string {
  return value.toLocaleString(localeOf(lang));
}

/** Format a sample rate with separators matching the active language. */
export function formatSampleRate(value: number, lang: Lang = "en"): string {
  return value.toLocaleString(localeOf(lang));
}

/** Format a Unix-millisecond timestamp as a locale date and time. */
export function formatDateTime(ms: number, lang: Lang = "en"): string {
  if (!Number.isFinite(ms) || ms <= 0) return "—";
  return new Date(ms).toLocaleString(localeOf(lang), {
    year: "numeric",
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Format an integer minor-unit amount (e.g. cents) using its ISO-4217 currency. */
export function formatMoney(amountMinor: number, currency: string, lang: Lang = "en"): string {
  if (!Number.isFinite(amountMinor)) return "—";
  const code = currency && currency.length === 3 ? currency.toUpperCase() : "EUR";
  try {
    return new Intl.NumberFormat(localeOf(lang), {
      style: "currency",
      currency: code,
    }).format(amountMinor / 100);
  } catch {
    return `${(amountMinor / 100).toFixed(2)} ${code}`;
  }
}

/** A translation key for a channel origin's short kind label. */
export function channelKindKey(id: ChannelId): string {
  switch (id.origin) {
    case "local_system":
      return "channel.system";
    case "local_device":
      return "channel.device";
    case "local_application":
      return "channel.application";
    case "remote_incoming":
      return "channel.remoteIn";
    case "remote_outgoing":
      return "channel.remoteOut";
  }
}

/** A stable, unique React key for a channel id. */
export function channelKey(id: ChannelId): string {
  switch (id.origin) {
    case "local_system":
      return "local_system";
    case "local_device":
      return `local_device:${id.ref_id.direction}:${id.ref_id.id}`;
    case "local_application":
      return `local_application:${id.ref_id}`;
    case "remote_incoming":
      return `remote_incoming:${id.ref_id.peer}:${id.ref_id.stream}`;
    case "remote_outgoing":
      return `remote_outgoing:${id.ref_id.peer}:${id.ref_id.stream}`;
  }
}
