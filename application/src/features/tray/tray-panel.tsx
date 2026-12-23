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

import { exit } from '@tauri-apps/plugin-process'
import React, { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'

import { 
    AudioLines, 
    Check, 
    Eye, 
    EyeOff, 
    Globe, 
    GripVertical, 
    Headphones,
    Info, 
    Laptop, 
    Mic, 
    MicOff, 
    Pencil,
    Pin,
    PinOff,
    Settings, 
    SlidersVertical, 
    Volume1, 
    Volume2,
    VolumeOff,
    VolumeX 
} from 'lucide-react'

import { cn, ErrorNote, EuterpeSlider, meterFraction, Volume3 } from '../../ui'

import { 
    useAction, 
    useAudioChangeListener, 
    useLoader, 
    useMeterPoll, 
    useMirrored, 
    useThrottledCallback,
    useUiMotion
 } from '../../lib/hooks'

import { api, isTauriRuntime } from '../../lib/api'
import { channelKey } from '../../lib/format'
import { useShortcutLabel, useShortcuts } from '../../lib/shortcuts'
import type { AudioDevice, ChannelId, MeterReading } from '../../lib/types'

import AudioVisualizer from '../../components/audio-visualizer'
import { BoostButton } from '../../components/boost-button'

/**
 * Reorder `next` so that every device already present in `current` keeps the
 * position it has and newly discovered devices are appended. The panel owns the
 * device order, so this keeps a hand-made arrangement alive while the snapshot
 * keeps refreshing in the background.
 */
function keepDeviceOrder(
    current: AudioDevice[],
    next: AudioDevice[],
): AudioDevice[] {
    const position = (device: AudioDevice) => {
        const index = current.findIndex((entry) => entry.id === device.id)
        return index === -1 ? current.length : index
    }

    return [...next].sort((a, b) => position(a) - position(b))
}

/** Upper bound of the low volume level, as a percentage. */
const LOW_VOLUME_PERCENT = 34
/** Upper bound of the medium volume level, as a percentage. */
const MEDIUM_VOLUME_PERCENT = 67

/**
 * Level icon for one source, derived from its kind, its volume and its mute
 * state.
 *
 * Output sources are graded in five steps: muted, silent, low (1-34%), medium
 * (35-67%) and loud (68-100%). The loud step uses the custom `Volume3` icon from
 * the design system, because `lucide-react` stops at `Volume2`.
 *
 * Muted sources are drawn in red so a muted one is recognisable at a glance.
 * Input sources only know "on" and "off", so they share one icon per state
 * instead of a graded scale.
 */
function volumeIcon(isInput: boolean, percent: number, muted: boolean): React.ReactNode {
    if (isInput) {
        if (muted) return <MicOff size={12} className='text-red-400' />
        if (percent === 0) return <MicOff size={12} />

        return <Mic size={12} />
    }

    if (muted) return <VolumeOff size={12} className='text-red-400' />
    if (percent === 0) return <VolumeX size={12} />
    if (percent <= LOW_VOLUME_PERCENT) return <Volume1 size={12} />
    if (percent <= MEDIUM_VOLUME_PERCENT) return <Volume2 size={12} />

    return <Volume3 size={12} />
}

/**
 * Live output level for one application, on the 0..100 scale the meter expects.
 *
 * The backend reports a linear peak in 0..1 through the application's output
 * tap. The peak is mapped through the same dB window the mixer meters use
 * (`meterFraction`), so the visualiser tracks loudness instead of amplitude and
 * only reaches the red zone near full scale. A source that is silent, not
 * metered yet or cannot be metered at all yields zero rather than a stuck value,
 * so the meter only ever animates on a real reading.
 */
function appMeterLevel(readings: Record<string, MeterReading>, appId: string): number {
    const reading = readings[channelKey({ origin: 'local_application', ref_id: appId })]
    if (!reading || reading.status !== 'ok' || !reading.level) return 0

    return meterFraction(reading.level.peak) * 100
}

/** Grace period a row stays mounted while its exit animation runs. */
const TRAY_EXIT_MS = 240

/** Stable row key for an application, safe to pass to `usePresence`. */
const appKey = (app: { id: string }) => app.id

/**
 * Keep a row mounted for a short grace period after it leaves `items`, so it can
 * animate out instead of vanishing.
 *
 * Entering is handled by an entrance animation on mount; a smooth exit needs the
 * row to stay in the tree while it animates, so a row that is gone is held for
 * `durationMs` and returned with `leaving: true`. A held row keeps the position
 * it had while live, so a row that stops never jumps before it fades.
 *
 * `keyOf` must be stable (defined outside the component). The hook recomputes
 * only when the set of keys changes, so the regular snapshot poll does not
 * disturb it.
 */
function usePresence<T>(
    items: T[],
    keyOf: (item: T) => string,
    durationMs: number,
): Array<{ item: T; leaving: boolean }> {
    const itemsRef = useRef(items)
    itemsRef.current = items

    const [rows, setRows] = useState<Array<{ key: string; item: T; leaving: boolean }>>(() =>
        items.map((item) => ({ key: keyOf(item), item, leaving: false })),
    )
    const rowsRef = useRef(rows)
    rowsRef.current = rows
    const timers = useRef(new Map<string, number>())

    const signature = items.map(keyOf).join('\u0000')

    useEffect(() => {
        const current = rowsRef.current
        const live = itemsRef.current
        const liveKeys = new Set(live.map(keyOf))

        // Arm removal for every row that just vanished.
        for (const row of current) {
            if (liveKeys.has(row.key) || timers.current.has(row.key)) continue

            const handle = window.setTimeout(() => {
                timers.current.delete(row.key)
                setRows((entries) => entries.filter((entry) => entry.key !== row.key))
            }, durationMs)
            timers.current.set(row.key, handle)
        }

        // A row that came back cancels its pending removal.
        for (const item of live) {
            const handle = timers.current.get(keyOf(item))
            if (handle === undefined) continue
            window.clearTimeout(handle)
            timers.current.delete(keyOf(item))
        }

        // Rebuild the list: live rows in their given order, plus rows on their
        // way out, each re-inserted where it used to sit.
        const ordered: Array<{ key: string; item: T; leaving: boolean }> = live.map((item) => ({
            key: keyOf(item),
            item,
            leaving: false,
        }))

        for (const row of current) {
            if (liveKeys.has(row.key)) continue
            const index = Math.max(0, Math.min(current.indexOf(row), ordered.length))
            ordered.splice(index, 0, { ...row, leaving: true })
        }

        setRows(ordered)
    }, [signature, durationMs])

    // Drop every pending timer when the surface goes away.
    useEffect(
        () => () => {
            for (const handle of timers.current.values()) window.clearTimeout(handle)
            timers.current.clear()
        },
        [],
    )

    return rows.map((row) => ({ item: row.item, leaving: row.leaving }))
}

/**
 * Volume row for a single source, device or application.
 *
 * It takes the values it shows instead of a whole device or process, so the
 * same row serves an endpoint and an application even though the two are
 * different snapshot records with different write commands.
 *
 * The value is mirrored locally so the thumb and the read-out follow the
 * pointer without waiting for the backend, while the write itself is throttled:
 * a fader reports every step, and one backend call per step would keep the
 * whole panel busy for as long as the user drags.
 */
interface TrayVolumeRowProps {
    name: string
    /** 0..1 level, or null when the backend cannot read one. */
    volume: number | null
    /** Mute state, or null when the backend cannot read one. */
    muted: boolean | null
    /** Input sources get the microphone icons; everything else is output. */
    isInput: boolean
    disabled: boolean
    muteDisabled: boolean

    onVolume: (volume: number) => void
    onMute: (muted: boolean) => void
}

const TrayVolumeRow: React.FC<TrayVolumeRowProps> = ({
    name,
    volume: sourceVolume,
    muted: sourceMuted,
    isInput,
    disabled,
    muteDisabled,
    onVolume,
    onMute,
}) => {
    const { t } = useTranslation()

    const [volume, setVolume] = useMirrored(sourceVolume, 0)
    const [muted, setMuted] = useMirrored(sourceMuted, false)

    // The read-out is editable, so the value being typed is kept as text while
    // the field has focus; it only turns into a volume change when committed.
    // That keeps a half-finished entry ("1" on the way to "100") visible.
    const [percentDraft, setPercentDraft] = useState<string | null>(null)

    const writeVolume = useThrottledCallback((next: number) => onVolume(next))

    // The fader works on the 0..1 level the backend uses; the read-out is the
    // same value as a whole percentage.
    const percent = Math.round(volume * 100)

    // Turning the typed percentage back into a level. An invalid or empty entry
    // is ignored, out-of-range entries are clamped, and a value that already
    // matches the current level writes nothing.
    const commitPercent = () => {
        const parsed = Number.parseInt(percentDraft ?? '', 10)
        setPercentDraft(null)
        if (!Number.isInteger(parsed)) return

        const next = Math.min(100, Math.max(0, parsed)) / 100
        if (next === volume) return

        setVolume(next)
        writeVolume(next)
    }

    return (
        <>
            <button
                type='button'
                onClick={() => {
                    setMuted(!muted)
                    onMute(!muted)
                }}
                disabled={muteDisabled}
                aria-label={muted ? t('common.unmute') : t('devices.muteLabel', { name })}
                className='tray-motion flex w-6 shrink-0 cursor-pointer items-center justify-center text-white/55 hover:text-white disabled:cursor-default disabled:opacity-40'
            >
                {volumeIcon(isInput, percent, muted)}
            </button>

            <EuterpeSlider
                className='flex-1'
                value={volume}
                onChange={(next) => {
                    setVolume(next)
                    writeVolume(next)
                }}
                min={0}
                max={1}
                step={0.01}
                disabled={disabled}
                label={name}
            />

            <span className='flex w-12 shrink-0 items-center justify-end'>
                <input
                    type='text'
                    inputMode='numeric'
                    value={percentDraft ?? String(percent)}
                    disabled={disabled}
                    aria-label={t('devices.volumeLabel', { name })}
                    // Typing into the field sits on the same row as the fader,
                    // so it keeps its own draft and only commits on blur/Enter.
                    onFocus={() => setPercentDraft(String(percent))}
                    onChange={(event) => setPercentDraft(event.target.value.replace(/\D/g, ''))}
                    onBlur={commitPercent}
                    onKeyDown={(event) => {
                        if (event.key === 'Enter') event.currentTarget.blur()
                    }}
                    className='tray-motion w-8 rounded-sm bg-transparent text-right text-[12px] font-semibold tabular-nums text-white/55 outline-none hover:bg-white/10 focus:bg-white/10 focus:text-white disabled:cursor-default disabled:hover:bg-transparent'
                />

                <span className='text-[12px] font-semibold text-white/55'>%</span>
            </span>
        </>
    )
}

const TrayPanel: React.FC = () => {
    const { t } = useTranslation()

    // The panel is the live surface, so it re-reads the snapshot on a short
    // interval: the backend batches and caches the expensive enumeration, which
    // is what makes the fast cadence affordable.
    const snapshot = useLoader(api.refreshSnapshot, 1500)
    // Writing a device volume is an imperative action; its failure is shown
    // inline. It deliberately does not re-read the snapshot: every row mirrors
    // its own volume locally, and re-reading the whole snapshot after each
    // fader step re-rendered the complete panel while the user was still
    // dragging. The poll above reconciles whatever changes elsewhere.
    const action = useAction()

    // Follow changes made outside EUTERPE — the keyboard volume keys, the
    // macOS menu-bar slider or a default-device switch in another app — so the
    // open panel and the tray match the live system state instead of only the
    // snapshot taken when the popup was opened.
    useAudioChangeListener(() => snapshot.reload())

    // Quitting is one action with two triggers — the shortcut below and the
    // footer button — and it matches the tray menu's "Quit EUTERPE".
    const quitApp = () => {
        if (isTauriRuntime()) void exit(0)
    }

    // The mixer is the always-reachable surface, so it also carries the
    // application's quit shortcut. The binding is not fixed here: it comes from
    // the shortcut registry, so a rebind made in the settings applies as soon
    // as it is stored.
    useShortcuts([{ id: 'app.quit', run: quitApp }])

    const quitLabel = useShortcutLabel('app.quit')

    // Audio ducking is a local audio feature. The panel only toggles the
    // master switch here; the profiles, their triggers and the reductions are
    // configured in the settings, so this stays a one-tap switch.
    const ducking = useLoader(api.duckingConfig)

    // Whether the UI animates is a persisted, on-by-default preference. It is
    // read here, in the tray itself, so this single switch covers every animated
    // element on the surface. A short poll applies a change made in the settings
    // without having to reopen the popup.
    const config = useLoader(api.config, 2000)
    const animations = config.data?.tray_animations ?? true
    // Publish the preference to the document root: `styles.css` reads it to
    // neutralise every transition and animation, and the slider reads it before
    // gliding. The same switch is applied in the main window, so one setting
    // covers the whole app.
    useUiMotion(animations)

    const toggleDucking = () => {
        const current = ducking.data
        if (!current) return

        void action.run(async () => {
            await api.setDuckingConfig({ ...current, master_enabled: !current.master_enabled })
            ducking.reload()
        })
    }

    const [mode, setMode] = useState<'speaker' | 'microphone' | 'edit'>('speaker')

    const [draggedDevice, setDraggedDevice] = useState<string | null>(null)
    const [outputDevices, setOutputDevices] = useState<AudioDevice[]>([])
    const [inputDevices, setInputDevices] = useState<AudioDevice[]>([])

    // The snapshot only supplies which devices exist; the order stays local so
    // dragging a device around is not undone by the next refresh.
    useEffect(() => {
        const all = snapshot.data?.devices ?? []

        setOutputDevices((current) => keepDeviceOrder(current, all.filter((device) => device.direction === 'output')))
        setInputDevices((current) => keepDeviceOrder(current, all.filter((device) => device.direction === 'input')))
    }, [snapshot.data])

    const activeOutput = outputDevices.find((device) => device.is_default)?.name ?? t('tray.audio.noActiveOutput')
    const activeInput = inputDevices.find((device) => device.is_default)?.name ?? t('tray.audio.noActiveInput')

    const isEditing = mode === 'edit'

    // Endpoints the user hid stay in the list so edit mode can bring them back,
    // but are dropped from the speaker/microphone views. The flag is panel-local:
    // the backend exposes no persisted "enabled" state per endpoint.
    const [hiddenDevices, setHiddenDevices] = useState<string[]>([])

    // The position typed into a row's priority field. It is kept as text so a
    // half-finished entry ("1" on the way to "12") stays visible; the value only
    // turns into a reorder when it is committed.
    const [priorityDraft, setPriorityDraft] = useState<{ id: string; value: string } | null>(null)

    const devices = (mode === 'microphone' ? inputDevices : outputDevices).filter(
        (device) => isEditing || !hiddenDevices.includes(device.id)
    )

    const toggleDeviceVisibility = (id: string) => {
        setHiddenDevices((current) =>
            current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id]
        )
    }

    // Leaving edit mode has to drop the drag marker too, otherwise the row the
    // user happened to drag stays dimmed in the normal view.
    useEffect(() => {
        if (!isEditing) setDraggedDevice(null)
    }, [isEditing])

    // A reorder ends wherever the pointer is released, including outside the
    // panel, so the window owns the release rather than the row.
    useEffect(() => {
        if (!draggedDevice) return undefined

        const end = () => setDraggedDevice(null)

        window.addEventListener('pointerup', end)
        window.addEventListener('pointercancel', end)

        return () => {
            window.removeEventListener('pointerup', end)
            window.removeEventListener('pointercancel', end)
        }
    }, [draggedDevice])

    // Applications the panel shows: every application the host currently sees
    // playing audio, plus the ones the user pinned or ignored. Helpers and
    // daemons are backend-classified as `helper`/`system`, so they are dropped
    // here: the compact tray surface lists applications only, never background
    // processes. A pinned application stays listed while it is silent, so a
    // source the user cares about never disappears just because it went quiet,
    // and an ignored one stays listed so its greyed-out state remains visible.
    // Both flags are panel-local, like the device visibility above: the popup is
    // hidden, not destroyed, so they outlive a closed popup.
    const [pinnedApps, setPinnedApps] = useState<string[]>([])

    const toggleAppPin = (id: string) => {
        setPinnedApps((current) =>
            current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id]
        )
    }

    // Applications the user marked as ignored. They are drawn greyed out, so an
    // ignored source is visibly de-emphasised without being removed from the
    // list the way a hidden device is.
    const [ignoredApps, setIgnoredApps] = useState<string[]>([])

    const toggleAppIgnore = (id: string) => {
        setIgnoredApps((current) =>
            current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id]
        )
    }

    const apps = (snapshot.data?.processes ?? []).filter(
        (process) =>
            process.kind === 'application' &&
            (process.is_outputting ||
                pinnedApps.includes(process.id) ||
                ignoredApps.includes(process.id))
    )

    /** Whether one application is currently marked as ignored. */
    const appIgnored = (app: { id: string }): boolean => ignoredApps.includes(app.id)

    /** Whether the backend can raise an application's window on a click. */
    const canActivate = snapshot.data?.capabilities.process_activation ?? false

    // Live levels for the applications that are actually playing. The snapshot's
    // own volume is a setting, not a signal, so it cannot drive the meter; the
    // backend meters each application's output tap instead. Silent pinned sources
    // are left out so pinning one does not open a tap for it. Polling is gated on
    // the backend's output-metering capability, so an unsupported backend is not
    // queried at all and the meter simply stays flat.
    const meterSources: ChannelId[] = apps
        .filter((app) => app.is_outputting)
        .map((app) => ({
            origin: 'local_application',
            ref_id: app.id,
        }))
    const canMeter = snapshot.data?.capabilities.output_metering ?? false
    const readings = useMeterPoll(meterSources, canMeter && meterSources.length > 0, 100)

    // Optimistic mute state, keyed by application id. The snapshot that carries
    // the authoritative flag is polled, so a mute toggled here would otherwise
    // take a whole poll interval to reach the visualiser and the mute icon. The
    // override is dropped as soon as the snapshot reports the same value, so a
    // change made anywhere else still wins.
    const [muteOverrides, setMuteOverrides] = useState<Record<string, boolean>>({})

    useEffect(() => {
        const processes = snapshot.data?.processes
        if (!processes) return
        setMuteOverrides((current) => {
            let next: Record<string, boolean> | null = null
            for (const process of processes) {
                const override = current[process.id]
                if (override === undefined || override !== (process.muted ?? false)) continue
                next ??= { ...current }
                delete next[process.id]
            }
            return next ?? current
        })
    }, [snapshot.data])

    /** Mute state to display: the local toggle first, then the snapshot. */
    const appMuted = (app: { id: string; muted: boolean | null }): boolean =>
        muteOverrides[app.id] ?? app.muted ?? false

    const setAppMuted = (appId: string, muted: boolean) => {
        setMuteOverrides((current) => ({ ...current, [appId]: muted }))
        void action.run(() => api.setProcessMute(appId, muted))
    }

    // Rows to render in the normal audio list. The presence helper keeps a row
    // mounted for a short grace period after it leaves `apps`, so an application
    // that stops playing animates out instead of blinking away. Edit mode draws
    // its own two-column grid from `apps` directly, so it does not use this.
    const appRows = usePresence(apps, appKey, animations ? TRAY_EXIT_MS : 0)

    const moveDevice = (from: string, to: string) => {
        const setter = mode === 'microphone' ? setInputDevices : setOutputDevices

        setter((devices) => {
            const updated = [...devices]
            const fromIndex = updated.findIndex((device) => device.id === from)
            const toIndex = updated.findIndex((device) => device.id === to)

            if (fromIndex === -1 || toIndex === -1) return devices

            const [item] = updated.splice(fromIndex, 1)
            updated.splice(toIndex, 0, item)

            return updated
        })
    }

    // The typed priority is a 1-based position, so entering a number moves the
    // row exactly where dragging it onto that row would put it. Out-of-range
    // entries and the row's own position are ignored, which also covers the
    // commit that happens when a field loses focus without being edited.
    const commitPriority = (device: AudioDevice, value: string) => {
        setPriorityDraft(null)

        const target = Number.parseInt(value, 10)
        if (!Number.isInteger(target) || target < 1 || target > devices.length) return

        const destination = devices[target - 1]
        if (!destination || destination.id === device.id) return

        moveDevice(device.id, destination.id)
    }

    return (
        <div
            className='flex h-full w-full flex-col overflow-hidden bg-[#001724] text-content rounded-2xl'
        >
            <header className='flex h-12 shrink-0 items-center justify-between px-5'>
                <div className='flex items-center gap-1'>
                    <button
                        onClick={() => setMode('speaker')}
                        className={cn(
                            'tray-motion flex h-7 w-7 items-center justify-center rounded-lg cursor-pointer',
                            mode === 'speaker' ? 'bg-white/12 text-white' : 'text-gray-500 hover:bg-white/6 hover:text-gray-200'
                        )}
                    >
                        <Volume2 size={12} />
                    </button>

                    <button
                        onClick={() => setMode('microphone')}
                        className={cn(
                            'tray-motion flex h-7 w-7 items-center justify-center rounded-lg cursor-pointer',
                            mode === 'microphone' ? 'bg-white/12 text-white' : 'text-gray-500 hover:bg-white/6 hover:text-gray-200'
                        )}
                    >
                        <Mic size={12} />
                    </button>
                </div>

                <div className='flex min-w-0 flex-1 items-center justify-center'>
                    {isEditing ? (
                        <span key='editing' className='tray-fade-in truncate text-[9px] font-semibold text-white/55'>
                            {t('tray.header.mode.editing')}
                        </span>
                    ) : (
                        <div key='viewing' className='tray-fade-in flex min-w-0 items-center gap-2 text-[9px] font-medium text-white/55'>
                            <Volume2 size={12} className='shrink-0' />
                            <span className='max-w-38.75 truncate'>{activeOutput}</span>

                            <span>·</span>

                            <Mic size={12} className='shrink-0' />
                            <span className='max-w-38.75 truncate'>{activeInput}</span>
                        </div>
                    )}
                </div>

                <div className='flex items-center gap-4'>
                    <button
                        onClick={() => setMode(isEditing ? 'speaker' : 'edit')}
                        className='tray-motion text-gray-400 hover:text-gray-200'
                    >
                        {isEditing ? (
                            <Check key='check' size={12} className='tray-fade-in' />
                        ) : (
                            <Pencil key='pencil' size={12} className='tray-fade-in' />
                        )}
                    </button>

                    <button
                        className='tray-motion text-gray-400 hover:text-gray-200'
                    >
                        <Settings size={12} />
                    </button>
                </div>
            </header>

            <section className='scrollbar-hidden min-h-0 flex-1 overflow-y-auto px-5 pb-3'>
                {action.error && <ErrorNote message={action.error} />}

                {devices.map((device, index) => (
                    <div
                        key={`${device.id}-${mode}`}
                        onPointerDown={(event) => {
                            if (!isEditing) return
                            event.preventDefault()

                            setDraggedDevice(device.id)
                        }}
                        onPointerEnter={() => {
                            if (isEditing && draggedDevice) moveDevice(draggedDevice, device.id)
                        }}
                        onClick={() => {
                            if (isEditing || device.is_default || !snapshot.data?.capabilities.default_device_switch) return
                            void action.run(() => api.setDefaultDevice(device.direction, device.id))
                        }}
                        style={animations ? { animationDelay: `${Math.min(index, 10) * 25}ms` } : undefined}
                        className={cn(
                            'tray-motion tray-row-enter flex h-10 select-none items-center gap-4 rounded-lg',
                            'px-3 hover:bg-white/10',
                            isEditing ? 'cursor-grab active:cursor-grabbing' : '',
                            draggedDevice === device.id ? 'opacity-40' : ''
                        )}
                    >
                        {isEditing && (
                            <div className='flex w-10 items-center gap-0.75 text-gray-500'>
                                <GripVertical size={14} />

                                <input
                                    type='text'
                                    inputMode='numeric'
                                    value={priorityDraft?.id === device.id ? priorityDraft.value : String(index + 1)}
                                    title={t('tray.header.mode.editing')}
                                    aria-label={t('tray.header.mode.editing')}
                                    onPointerDown={(event) => event.stopPropagation()}
                                    onFocus={() => setPriorityDraft({ id: device.id, value: String(index + 1) })}
                                    onChange={(event) =>
                                        setPriorityDraft({ id: device.id, value: event.target.value.replace(/\D/g, '') })
                                    }
                                    onBlur={() =>
                                        commitPriority(device, priorityDraft?.id === device.id ? priorityDraft.value : String(index + 1))
                                    }
                                    onKeyDown={(event) => {
                                        if (event.key === 'Enter') event.currentTarget.blur()
                                    }}
                                    className='tray-motion w-5 rounded-sm bg-transparent text-center text-[8px] font-semibold text-gray-400 outline-none hover:bg-white/10 focus:bg-white/10 focus:text-white'
                                />
                            </div>
                        )}

                        <div className={cn(
                            'flex size-6.5 shrink-0 items-center justify-center rounded-md',
                            device.is_default && !isEditing ? 'bg-accent/40' : 'bg-white/10'
                        )}>
                            {device.is_virtual 
                                ? <AudioLines size={13} className='text-white' /> 
                                : <Laptop size={13} className='text-white' />
                            }
                        </div>

                        <div className='min-w-0 flex-1'>
                            <div className='flex items-center gap-2'>
                                <span className='truncate text-[12px] font-medium'>
                                    {device.name}
                                </span>

                                {isEditing && device.is_default && (
                                    <span className='rounded-full bg-white/12 px-3 py-1 text-[8px] font-bold text-white/65'>
                                        {t('tray.audio.defaultDevice')}
                                    </span>
                                )}
                            </div>
                        </div>

                        {!isEditing ? (
                            <TrayVolumeRow
                                name={device.name}
                                volume={device.volume}
                                muted={device.muted}
                                isInput={device.direction === 'input'}
                                disabled={device.volume == null || !snapshot.data?.capabilities.device_volume}
                                muteDisabled={device.muted == null || !snapshot.data?.capabilities.device_mute}
                                onVolume={(volume) =>
                                    void action.run(() => api.setDeviceVolume(device.id, device.direction, volume))
                                }
                                onMute={(muted) =>
                                    void action.run(() => api.setDeviceMute(device.id, device.direction, muted))
                                }
                            />
                        ) : (
                            <div className='flex items-center gap-5'>
                                <button
                                    type='button'
                                    onClick={() => toggleDeviceVisibility(device.id)}
                                    title={hiddenDevices.includes(device.id) ? t('tray.restore') : t('tray.ignore')}
                                    className='tray-motion text-white/40 hover:text-white'
                                >
                                    {hiddenDevices.includes(device.id) ? <EyeOff size={12} className='text-red-400' /> : <Eye size={12} />}
                                </button>

                                <button
                                    type='button'
                                    title={t('tray.deviceInfo')}
                                    className='tray-motion text-white/40 hover:text-white'
                                >
                                    <Info size={12} />
                                </button>
                            </div>
                        )}
                    </div>
                ))}
            </section>

            <div className='relative shrink-0'>
                {devices.length > 2 && (
                    <div className='scroll-shade tray-fade-in pointer-events-none absolute inset-x-0 bottom-full h-5' />
                )}

                <div className='mx-8 border-t border-white/14' />
            </div>

            <section className='shrink-0 px-5 py-3'>
                <h2 className='mb-1 text-[12px] font-bold tracking-[0.1rem] text-white/40'>
                    {t('tray.audio.title').toUpperCase()}
                </h2>

                <div className='scrollbar-hidden h-30 overflow-y-auto'>
                    {isEditing ? (
                        <div className='grid grid-cols-2 gap-2 py-0.5'>
                            {apps.map((app) => {
                                const ignored = appIgnored(app)

                                return (
                                <div
                                    key={app.id}
                                    className='tray-motion tray-row-enter flex h-10 items-center gap-1.5 rounded-md px-2 hover:bg-white/6'
                                >
                                    {app.icon ? (
                                        <img
                                            src={app.icon}
                                            alt=''
                                            className={cn('size-6.25 shrink-0 rounded', ignored && 'opacity-40 grayscale')}
                                            draggable={false}
                                        />
                                    ) : (
                                        <span className={cn('grid size-6.25 shrink-0 place-items-center rounded bg-white/10 text-[10px] font-semibold text-white/60', ignored && 'opacity-40')}>
                                            {app.name.charAt(0).toUpperCase()}
                                        </span>
                                    )}

                                    <span className={cn('min-w-0 flex-1 truncate text-xs font-medium', ignored ? 'text-white/40' : 'text-white')}>
                                        {app.name}
                                    </span>

                                    <button
                                        type='button'
                                        onClick={() => toggleAppPin(app.id)}
                                        title={pinnedApps.includes(app.id) ? t('tray.unpin') : t('tray.pin')}
                                        className='tray-motion shrink-0 p-1 text-white/50 hover:text-white'
                                    >
                                        {pinnedApps.includes(app.id) ? (
                                            <Pin size={13} className='text-accent' />
                                        ) : (
                                            <PinOff size={13} />
                                        )}
                                    </button>

                                    {/* Ignored sources stay listed but greyed out, so
                                        the toggle is the second control after the pin. */}
                                    <button
                                        type='button'
                                        onClick={() => toggleAppIgnore(app.id)}
                                        title={ignored ? t('tray.audio.unignore') : t('tray.audio.ignore')}
                                        className='tray-motion shrink-0 p-1 text-white/50 hover:text-white'
                                    >
                                        {ignored ? (
                                            <EyeOff size={13} className='text-red-400' />
                                        ) : (
                                            <Eye size={13} />
                                        )}
                                    </button>
                                </div>
                                )
                            })}
                        </div>
                    ) : appRows.length > 0 ? appRows.map(({ item: app, leaving }, index) => {
                        const ignored = appIgnored(app)
                        const icon = app.icon ? (
                            <img
                                src={app.icon}
                                alt=''
                                className={cn('size-6.25 shrink-0 rounded', ignored && 'opacity-40 grayscale')}
                                draggable={false}
                            />
                        ) : (
                            <span className={cn('grid size-6.25 shrink-0 place-items-center rounded bg-white/10 text-[10px] font-semibold text-white/60', ignored && 'opacity-40')}>
                                {app.name.charAt(0).toUpperCase()}
                            </span>
                        )

                        return (
                        <div
                            key={app.id}
                            style={animations && !leaving ? { animationDelay: `${Math.min(index, 10) * 30}ms` } : undefined}
                            className={cn(
                                'tray-motion flex h-10 items-center gap-2 rounded-md px-1 hover:bg-white/10',
                                leaving ? 'tray-row-leave' : 'tray-row-enter'
                            )}
                        >
                            <AudioVisualizer
                                level={appMeterLevel(readings, app.id)}
                                muted={appMuted(app)}
                                className={cn('shrink-0', ignored && 'opacity-40')}
                            />

                            {/* Clicking the icon raises the application's window, a
                                backend that cannot do it keeps the icon a plain
                                image instead of a button that does nothing. */}
                            {canActivate ? (
                                <button
                                    type='button'
                                    onClick={() => void action.run(() => api.activateProcess(app.id))}
                                    title={t('tray.audio.foreground')}
                                    className='tray-motion shrink-0 rounded hover:bg-white/10'
                                >
                                    {icon}
                                </button>
                            ) : (
                                icon
                            )}

                            <span className={cn('min-w-0 flex-1 truncate text-xs font-medium', ignored ? 'text-white/40' : 'text-white')}>
                                {app.name}
                            </span>
                            
                            {/* A boosted application reports a factor above 1; the fader
                                and its read-out stay in the plain 0..100% range, and the
                                boost itself is shown by the button's chevrons. */}
                            <TrayVolumeRow
                                name={app.name}
                                volume={app.volume == null ? null : Math.min(app.volume, 1)}
                                muted={appMuted(app)}
                                isInput={false}
                                disabled={app.volume == null || !snapshot.data?.capabilities.per_process_volume}
                                muteDisabled={app.muted == null || !snapshot.data?.capabilities.per_process_mute}
                                onVolume={(volume) =>
                                    void action.run(() => api.setProcessVolume(app.id, volume))
                                }
                                onMute={(muted) => setAppMuted(app.id, muted)}
                            />

                            {snapshot.data?.capabilities.volume_boost && (
                                <BoostButton
                                    volume={app.volume ?? 1}
                                    onChange={(factor) =>
                                        void action.run(() => api.setProcessVolume(app.id, factor))
                                    }
                                />
                            )}
                                        
                            <button className='tray-motion text-white/65 p-1.5 hover:text-white hover:bg-white/6 rounded-md'>
                                <Globe size={14} />
                            </button>

                            <button className='tray-motion text-white/50 p-1.5 hover:text-white hover:bg-white/6 rounded-md'>
                                <SlidersVertical size={14} />
                            </button>
                        </div>
                        )
                    }) : (
                        <div className='flex h-full flex-col items-center justify-center gap-3 px-5 text-center'>
                            <VolumeX size={32} className='shrink-0 text-gray-400' />

                            <span className='text-[11px] font-medium text-white/40'>
                                {t('tray.audio.noAudioPlaying')}
                            </span>
                        </div>
                    )}
                </div>
            </section>

            <div className='relative shrink-0'>
                {appRows.length > 3 && (
                    <div className='scroll-shade tray-fade-in pointer-events-none absolute inset-x-0 bottom-full h-5' />
                )}

                <div className='mx-8 border-t border-white/14' />
            </div>

            <div className='flex shrink-0 items-center justify-between px-5 py-3'>
                <button
                    type='button'
                    onClick={toggleDucking}
                    disabled={!ducking.data}
                    aria-pressed={ducking.data?.master_enabled ?? false}
                    title={t('tray.ducking')}
                    aria-label={t('tray.ducking')}
                    className={cn(
                        'tray-motion flex cursor-pointer items-center gap-1.5 rounded-md border px-2 py-0.5 text-[10px] font-semibold disabled:cursor-default disabled:opacity-40',
                        ducking.data?.master_enabled
                            ? 'border-accent/50 bg-accent/25 text-white'
                            : 'border-white/12 bg-white/6 text-white/50 hover:bg-white/12 hover:text-white'
                    )}
                >
                    <Headphones size={11} />
                    {t('tray.ducking')}
                </button>

                <span
                    role='button'
                    tabIndex={0}
                    onClick={quitApp}
                    onKeyDown={(event) => {
                        if (event.key === 'Enter' || event.key === ' ') quitApp()
                    }}
                    title={t('tray.quit')}
                    aria-label={t('tray.quit')}
                    className='tray-motion cursor-pointer rounded-md border border-white/12 bg-white/6 px-2 py-0.5 font-mono text-[10px] font-semibold text-white/50 hover:bg-white/12 hover:text-white'
                >
                    {t('tray.quit') + " "}
                    {quitLabel}
                </span>
            </div>
        </div>
    )
}

export default TrayPanel