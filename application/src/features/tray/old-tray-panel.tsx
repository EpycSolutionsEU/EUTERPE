/**
 * System-tray mixer surface, shared by macOS, Windows and Linux.
 *
 * The tray popup renders this component instead of the full application shell
 * (see `main.tsx`), so the always-reachable mixer fits the compact 340x520 popup
 * while reusing the exact same Tauri commands, mapping helpers and design-system
 * components as the local mixer section.
 *
 * The layout follows the well-known compact mixer pattern: one row per source
 * with its icon, name, live level, fader and mute, plus per-application boost
 * and output routing on the platforms that really support them. Output and input
 * endpoints are reachable through a device tab strip; pinning, hiding and
 * reordering are user decisions persisted through the tray configuration.
 */

import {
  Check,
  Eye,
  EyeOff,
  GripVertical,
  MoreHorizontal,
  SlidersHorizontal,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { useTranslation } from "react-i18next";

import {
  DropdownMenuItem,
  EuterpeIconButton,
  ErrorNote,
  Popover,
  StatusBadge,
} from "../../ui";
import { api } from "../../lib/api";
import { channelKey } from "../../lib/format";
import {
  useAction,
  useAudioChangeListener,
  useLoader,
  useMeterPoll,
  useTheme,
} from "../../lib/hooks";
import {
  canMuteOf,
  meterable,
  osVolumeOf,
  setChannelVolume,
} from "../../lib/mixer";
import type {
  AudioDevice,
  ChannelCommand,
  MixerChannel,
  TrayConfig,
} from "../../lib/types";

import { DeviceTab } from "./tray-controls";
import {
  DEFAULT_TRAY,
  DENSITIES,
  MAX_BOOST,
  canBoostOf,
  canRouteOf,
  matchesTab,
  sortRows,
} from "./tray-layout";
import { TrayRow } from "./tray-source-row";

export default function TrayPanel() {
  const { t } = useTranslation();
  const channels = useLoader(api.channels, 1500);
  const snapshot = useLoader(api.refreshSnapshot, 6000);
  const config = useLoader(api.config);
  const trayLoader = useLoader(api.trayConfig);
  const action = useAction(channels.reload);
  const layout = useAction();

  const [tray, setTray] = useState<TrayConfig>(DEFAULT_TRAY);
  const [editMode, setEditMode] = useState(false);
  const [showIgnored, setShowIgnored] = useState(false);
  const [activeTab, setActiveTab] = useState<string | null>(null);
  const [focusIndex, setFocusIndex] = useState<number | null>(null);
  const [dragFrom, setDragFrom] = useState<number | null>(null);

  const rowRefs = useRef<Array<HTMLDivElement | null>>([]);

  // The popup is its own webview, so it applies the persisted theme itself.
  useTheme(config.data ? config.data.dark_theme : null);

  // Seed the layout from the backend once it has loaded.
  useEffect(() => {
    if (trayLoader.data) setTray(trayLoader.data);
  }, [trayLoader.data]);

  // Re-read the OS volume backing every channel when the system reports a
  // change made outside EUTERPE (keyboard volume keys, the main window).
  useAudioChangeListener(() => {
    snapshot.reload();
    channels.reload();
  });

  const list = channels.data ?? [];
  const capabilities = snapshot.data?.capabilities ?? null;

  // The tray panel never shows background helpers or daemons.
  const visible = useMemo(
    () => list.filter((channel) => channel.kind !== "helper"),
    [list],
  );

  const outputDevices = useMemo(
    () =>
      (snapshot.data?.devices ?? []).filter(
        (device) => device.direction === "output",
      ),
    [snapshot.data],
  );
  const inputDevices = useMemo(
    () =>
      (snapshot.data?.devices ?? []).filter(
        (device) => device.direction === "input",
      ),
    [snapshot.data],
  );

  // Drop a tab that points at a device that has since disappeared.
  useEffect(() => {
    if (
      activeTab &&
      !outputDevices.some((d) => d.id === activeTab) &&
      !inputDevices.some((d) => d.id === activeTab)
    ) {
      setActiveTab(null);
    }
  }, [activeTab, outputDevices, inputDevices]);

  const ignoredSet = useMemo(() => new Set(tray.ignored), [tray.ignored]);
  const pinnedSet = useMemo(() => new Set(tray.pinned), [tray.pinned]);

  const rows = useMemo(() => {
    const filtered = visible
      .filter((channel) =>
        activeTab ? matchesTab(channel, activeTab, snapshot.data) : true,
      )
      .filter(
        (channel) => showIgnored || !ignoredSet.has(channelKey(channel.id)),
      );
    return sortRows(filtered, tray);
  }, [visible, activeTab, snapshot.data, showIgnored, ignoredSet, tray]);

  // Only sources the backend can meter and that are actually outputting are
  // polled, exactly like the full mixer, so the popup stays cheap.
  const outputtingApps = useMemo(() => {
    const set = new Set<string>();
    for (const process of snapshot.data?.processes ?? []) {
      if (process.is_outputting) set.add(process.id);
    }
    return set;
  }, [snapshot.data]);

  const supportedIds = useMemo(() => {
    const set = new Set<string>();
    for (const channel of rows) {
      if (!meterable(channel, capabilities)) continue;
      // Input endpoints are never metered automatically. Measuring a
      // microphone requires opening a real capture stream, which makes the
      // device (a connected phone, for example) light up as 'in use' in the
      // operating system. EUTERPE therefore leaves input endpoints untouched
      // and never activates a phone's microphone on its own.
      if (
        channel.id.origin === "local_device" &&
        channel.id.ref_id.direction === "input"
      ) {
        continue;
      }
      if (
        channel.id.origin === "local_application" &&
        !outputtingApps.has(channel.id.ref_id)
      ) {
        continue;
      }
      set.add(channelKey(channel.id));
    }
    return set;
  }, [rows, capabilities, outputtingApps]);

  const meterSources = useMemo(
    () =>
      rows
        .filter((channel) => supportedIds.has(channelKey(channel.id)))
        .map((c) => c.id),
    [rows, supportedIds],
  );

  const readings = useMeterPoll(meterSources, meterSources.length > 0);

  /* --- Persisted layout ------------------------------------------------- */

  const persist = useCallback(
    (next: TrayConfig) => {
      setTray(next);
      void layout.run(() => api.setTrayConfig(next));
    },
    [layout],
  );

  const togglePin = (key: string) =>
    persist({
      ...tray,
      pinned: pinnedSet.has(key)
        ? tray.pinned.filter((k) => k !== key)
        : [...tray.pinned, key],
    });

  const toggleIgnore = (key: string) =>
    persist({
      ...tray,
      ignored: ignoredSet.has(key)
        ? tray.ignored.filter((k) => k !== key)
        : [...tray.ignored, key],
    });

  const reorderTo = (from: number, to: number) => {
    if (to < 0 || to >= rows.length || from === to) return;
    const keys = rows.map((channel) => channelKey(channel.id));
    const [moved] = keys.splice(from, 1);
    keys.splice(to, 0, moved);
    persist({ ...tray, order: keys });
    setFocusIndex(to);
    requestAnimationFrame(() => rowRefs.current[to]?.focus());
  };

  /* --- Keyboard navigation --------------------------------------------- */

  const focusRow = (index: number) => {
    if (rows.length === 0) return;
    const clamped = Math.min(rows.length - 1, Math.max(0, index));
    setFocusIndex(clamped);
    rowRefs.current[clamped]?.focus();
  };

  const onRowKeyDown = (
    event: KeyboardEvent<HTMLDivElement>,
    index: number,
  ) => {
    const row = rows[index];
    if (!row) return;

    // Edit mode: Shift+Arrow reorders the row instead of moving focus.
    if (
      editMode &&
      event.shiftKey &&
      (event.key === "ArrowDown" || event.key === "ArrowUp")
    ) {
      event.preventDefault();
      reorderTo(index, index + (event.key === "ArrowDown" ? 1 : -1));
      return;
    }

    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        focusRow(index + 1);
        return;
      case "ArrowUp":
        event.preventDefault();
        focusRow(index - 1);
        return;
      case "Home":
        event.preventDefault();
        focusRow(0);
        return;
      case "End":
        event.preventDefault();
        focusRow(rows.length - 1);
        return;
      default:
        break;
    }

    // Everything below acts on the row itself; inner controls keep their keys.
    if (event.target !== event.currentTarget) return;

    if (event.key === " " || event.key === "Enter") {
      event.preventDefault();
      if (canMuteOf(row, capabilities)) {
        runCommand(row, { op: "set_mute", muted: !row.muted });
      }
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      event.preventDefault();
      const step = 0.05;
      const current = osVolumeOf(row.id, snapshot.data) ?? 0;
      const ceiling = canBoostOf(row, capabilities) ? MAX_BOOST : 1;
      const next = Math.min(
        ceiling,
        Math.max(0, current + (event.key === "ArrowRight" ? step : -step)),
      );
      runVolume(row, next);
    }
  };

  /* --- Actions ---------------------------------------------------------- */

  const runCommand = (channel: MixerChannel, command: ChannelCommand) => {
    void action.run(() => api.applyChannelCommand(channel.id, command));
  };

  const runVolume = (channel: MixerChannel, volume: number) => {
    void action.run(() => setChannelVolume(channel, volume));
  };

  const runRoute = (channel: MixerChannel, device: AudioDevice) => {
    if (channel.id.origin !== "local_application") return;
    // Narrow before entering the callback: control-flow narrowing does not
    // survive into a closure created afterwards.
    const processId = channel.id.ref_id;
    void action.run(() => api.setProcessRoute(processId, device.id));
  };

  const error = channels.error ?? action.error ?? layout.error;

  return (
    <div className="flex h-full w-full flex-col overflow-hidden bg-[#001724]! text-content rounded-2xl">
      <header className="flex shrink-0 items-center justify-between gap-2 border-b border-surface-line px-3 py-2">
        <div className="flex items-center gap-2">
          <SlidersHorizontal size={14} className="text-accent" />
          <span className="text-xs font-semibold uppercase tracking-wide text-content-secondary">
            {t("tray.title")}
          </span>
          <StatusBadge tone="accent">{rows.length}</StatusBadge>
        </div>
        <div className="flex items-center gap-1">
          <EuterpeIconButton
            size="sm"
            variant={editMode ? "primary" : "ghost"}
            label={editMode ? t("tray.done") : t("tray.edit")}
            aria-pressed={editMode}
            onClick={() => setEditMode((prev) => !prev)}
          >
            {editMode ? <Check size={14} /> : <GripVertical size={14} />}
          </EuterpeIconButton>
          <Popover
            align="end"
            className="w-48 p-1"
            trigger={({ onClick, "aria-expanded": expanded }) => (
              <EuterpeIconButton
                size="sm"
                label={t("tray.menu")}
                aria-expanded={expanded}
                onClick={onClick}
              >
                <MoreHorizontal size={14} />
              </EuterpeIconButton>
            )}
          >
            <div className="px-2 pb-1 pt-1 text-[10px] uppercase tracking-wide text-content-muted">
              {t("tray.density")}
            </div>
            {DENSITIES.map((density) => (
              <DropdownMenuItem
                key={density}
                icon={
                  tray.density === density ? <Check size={13} /> : undefined
                }
                onSelect={() => persist({ ...tray, density })}
              >
                {t(`tray.density.${density}`)}
              </DropdownMenuItem>
            ))}
            <div className="my-1 border-t border-surface-line" />
            <DropdownMenuItem
              icon={showIgnored ? <Eye size={13} /> : <EyeOff size={13} />}
              onSelect={() => setShowIgnored((prev) => !prev)}
            >
              {t("tray.showIgnored")}
            </DropdownMenuItem>
          </Popover>
        </div>
      </header>

      {(outputDevices.length > 0 || inputDevices.length > 0) && (
        <div className="flex shrink-0 items-center gap-1 overflow-x-auto border-b border-surface-line px-2 py-1.5">
          <DeviceTab
            active={activeTab === null}
            onClick={() => setActiveTab(null)}
          >
            {t("tray.all")}
          </DeviceTab>
          {outputDevices.map((device) => (
            <DeviceTab
              key={device.id}
              active={activeTab === device.id}
              onClick={() => setActiveTab(device.id)}
            >
              {device.name}
            </DeviceTab>
          ))}
          {inputDevices.map((device) => (
            <DeviceTab
              key={device.id}
              active={activeTab === device.id}
              onClick={() => setActiveTab(device.id)}
            >
              {device.name}
            </DeviceTab>
          ))}
        </div>
      )}

      <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto p-2">
        {error && <ErrorNote message={error} />}

        {rows.length === 0 ? (
          <p className="px-2 py-6 text-center text-xs text-content-muted">
            {t("tray.noSources")}
          </p>
        ) : (
          rows.map((channel, index) => {
            const key = channelKey(channel.id);
            const capability = capabilities;
            return (
              <TrayRow
                key={key}
                channel={channel}
                index={index}
                count={rows.length}
                density={tray.density}
                snapshot={snapshot.data}
                capabilities={capability}
                osVolume={osVolumeOf(channel.id, snapshot.data)}
                reading={readings[key]}
                meterCapable={meterable(channel, capability)}
                monitored={supportedIds.has(key)}
                canMute={canMuteOf(channel, capability)}
                canBoost={canBoostOf(channel, capability)}
                canRoute={canRouteOf(channel, capability)}
                outputDevices={outputDevices}
                pinned={pinnedSet.has(key)}
                ignored={ignoredSet.has(key)}
                editMode={editMode}
                focused={focusIndex === index}
                setRef={(el) => {
                  rowRefs.current[index] = el;
                }}
                onFocus={() => setFocusIndex(index)}
                onKeyDown={(event) => onRowKeyDown(event, index)}
                onCommand={(command) => runCommand(channel, command)}
                onVolume={(volume) => runVolume(channel, volume)}
                onRoute={(device) => runRoute(channel, device)}
                onTogglePin={() => togglePin(key)}
                onToggleIgnore={() => toggleIgnore(key)}
                onReorder={(delta) => reorderTo(index, index + delta)}
                onDragStart={() => setDragFrom(index)}
                onDragOver={(event) => event.preventDefault()}
                onDrop={() => {
                  if (dragFrom !== null) reorderTo(dragFrom, index);
                  setDragFrom(null);
                }}
              />
            );
          })
        )}
      </div>

      {editMode && (
        <footer className="shrink-0 border-t border-surface-line px-3 py-1.5 text-[10px] text-content-muted">
          {t("tray.editHint")}
        </footer>
      )}
    </div>
  );
}
