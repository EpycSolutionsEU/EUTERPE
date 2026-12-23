/**
 * Audio-ducking settings: the management surface of the profile system.
 *
 * The whole feature is driven through its dedicated commands — the
 * configuration (master switch, grace period, application registry and the
 * profiles) is read with `get_ducking`, written back in a single `set_ducking`
 * call and observed live through `get_ducking_status`. The tray carries the
 * master switch; here the profiles, their triggers and the per-application
 * rules are configured. There is only ever one writer next to the single
 * engine, so this view never lowers a volume itself.
 */

import { Check, Copy, Headphones, Pencil, Plus, Trash2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  ContentSurface,
  EmptyState,
  ErrorNote,
  EuterpeButton,
  EuterpeCheckbox,
  EuterpeIconButton,
  EuterpeInput,
  EuterpeRadioGroup,
  EuterpeSelect,
  EuterpeSlider,
  EuterpeSwitch,
  LoadingState,
  SettingsRow,
  StatusBadge,
  type RadioOption,
  type SelectOption,
} from "../../ui";
import { api } from "../../lib/api";
import { useAction, useLoader, useThrottledCallback } from "../../lib/hooks";
import type {
  ApplicationRule,
  AudioProcess,
  DuckMode,
  DuckingConfig,
  DuckingProfile,
  TriggerKind,
} from "../../lib/types";

/** A known application, as shown in every picker and list of this view. */
interface AppRef {
  appId: string;
  name: string;
  icon: string | null;
}

/**
 * The stable application identity the host matches rules, triggers and the
 * registry by: the verified native application id when there is one, the
 * derived application id otherwise.
 */
function appIdentity(process: AudioProcess): string {
  return process.native_app_id ?? process.id;
}

/**
 * Merge the persistent registry with the currently running applications into
 * one catalogue. The registry wins for a known application, so its name and
 * icon stay stable while the application is closed.
 */
function buildCatalogue(config: DuckingConfig, running: AudioProcess[]): AppRef[] {
  const byId = new Map<string, AppRef>();
  for (const entry of config.registry) {
    byId.set(entry.app_id, { appId: entry.app_id, name: entry.name, icon: entry.icon });
  }
  for (const process of running) {
    const appId = appIdentity(process);
    if (!byId.has(appId)) {
      byId.set(appId, { appId, name: process.name, icon: process.icon });
    }
  }
  return [...byId.values()].sort((a, b) => a.name.localeCompare(b.name));
}

/** Application avatar: the resolved icon, or the name's initial as a fallback. */
function AppAvatar({ name, icon }: { name: string; icon: string | null }) {
  if (icon) {
    return <img src={icon} alt="" className="size-5 shrink-0 rounded" draggable={false} />;
  }
  return (
    <span className="grid size-5 shrink-0 place-items-center rounded bg-surface-overlay text-[10px] font-semibold text-content-muted">
      {name.charAt(0).toUpperCase()}
    </span>
  );
}

export function DuckingSettings() {
  const { t } = useTranslation();

  const config = useLoader(api.duckingConfig);
  const snapshot = useLoader(api.snapshot);
  const status = useLoader(api.duckingStatus, 1000);
  const action = useAction(config.reload);

  const [draft, setDraft] = useState<DuckingConfig | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [pendingRunning, setPendingRunning] = useState<string | null>(null);
  const [customId, setCustomId] = useState("");

  // Newest configuration for the throttled slider writes, which fire between
  // renders and must still persist the value the user just set.
  const latest = useRef<DuckingConfig | null>(null);

  useEffect(() => {
    if (config.data) {
      setDraft(config.data);
      latest.current = config.data;
    }
  }, [config.data]);

  const writeThrottled = useThrottledCallback(() => {
    const next = latest.current;
    if (next) void action.run(() => api.setDuckingConfig(next));
  });

  /** Adopt a new configuration locally and persist it (throttled for sliders). */
  const persist = (next: DuckingConfig, throttled = false) => {
    latest.current = next;
    setDraft(next);
    if (throttled) writeThrottled();
    else void action.run(() => api.setDuckingConfig(next));
  };

  const running = (snapshot.data?.processes ?? []).filter(
    (process) => process.kind === "application",
  );
  const catalogue = draft ? buildCatalogue(draft, running) : [];

  // Name lookup covering both identities the engine uses: registry ids and the
  // live process ids reported as the trigger.
  const names = new Map<string, string>();
  if (draft) for (const entry of draft.registry) names.set(entry.app_id, entry.name);
  for (const process of running) {
    names.set(process.id, process.name);
    if (process.native_app_id) names.set(process.native_app_id, process.name);
  }
  const nameOf = (appId: string) => names.get(appId) ?? appId;

  /**
   * Replace one profile and keep the registry in sync: every application a
   * profile references is registered, so a closed application never drops out
   * of the list just because it was added through a rule or a trigger.
   */
  const updateProfile = (updated: DuckingProfile, throttled = false) => {
    if (!draft) return;
    const next: DuckingProfile = { ...updated, modified_at: Date.now() };
    const referenced = [...next.trigger.apps, ...next.rules.map((rule) => rule.app_id)];
    let registry = draft.registry;
    for (const appId of referenced) {
      if (registry.some((entry) => entry.app_id === appId)) continue;
      const ref = catalogue.find((entry) => entry.appId === appId);
      registry = [
        ...registry,
        {
          app_id: appId,
          name: ref?.name ?? appId,
          icon: ref?.icon ?? null,
          added_at: Date.now(),
        },
      ];
    }
    persist(
      { ...draft, registry, profiles: draft.profiles.map((p) => (p.id === next.id ? next : p)) },
      throttled,
    );
  };

  const addProfile = () => {
    if (!draft) return;
    const id = crypto.randomUUID();
    const now = Date.now();
    const profile: DuckingProfile = {
      id,
      name: t("settings.ducking.profiles.newName"),
      description: "",
      enabled: true,
      trigger: { kind: "call", apps: [] },
      default_reduction_percent: 80,
      rules: [],
      created_at: now,
      modified_at: now,
    };
    persist({ ...draft, profiles: [...draft.profiles, profile] });
    setEditingId(id);
  };

  const duplicateProfile = (profile: DuckingProfile) => {
    if (!draft) return;
    const now = Date.now();
    const copy: DuckingProfile = {
      ...profile,
      id: crypto.randomUUID(),
      name: `${profile.name} ${t("settings.ducking.profiles.copySuffix")}`,
      trigger: { ...profile.trigger, apps: [...profile.trigger.apps] },
      rules: profile.rules.map((rule) => ({ ...rule, mode: { ...rule.mode } })),
      created_at: now,
      modified_at: now,
    };
    persist({ ...draft, profiles: [...draft.profiles, copy] });
  };

  const deleteProfile = (id: string) => {
    if (!draft) return;
    persist({ ...draft, profiles: draft.profiles.filter((profile) => profile.id !== id) });
    setEditingId((current) => (current === id ? null : current));
  };

  const addRegistryEntry = (ref: AppRef) => {
    if (!draft) return;
    if (draft.registry.some((entry) => entry.app_id === ref.appId)) return;
    persist({
      ...draft,
      registry: [
        ...draft.registry,
        { app_id: ref.appId, name: ref.name, icon: ref.icon, added_at: Date.now() },
      ],
    });
  };

  const removeRegistryEntry = (appId: string) => {
    if (!draft) return;
    // Removing an entry never touches the profiles: their rules keep the id.
    persist({ ...draft, registry: draft.registry.filter((entry) => entry.app_id !== appId) });
  };

  if (!draft) {
    return <LoadingState label={t("common.loading")} />;
  }

  const masterOn = draft.master_enabled;
  const live = status.data;
  const runningOptions: SelectOption[] = running
    .map((process) => ({ value: appIdentity(process), label: process.name, icon: process.icon }))
    .filter((option) => !draft.registry.some((entry) => entry.app_id === option.value))
    .map(({ value, label }) => ({ value, label }));

  return (
    <div className="space-y-4">
      {config.error && <ErrorNote message={config.error} />}
      {action.error && <ErrorNote message={action.error} />}

      {/* Master switch, grace period and the live status of the one engine. */}
      <ContentSurface title={t("settings.ducking.title")} description={t("settings.ducking.desc")}>
        <div className="space-y-4">
          <SettingsRow label={t("settings.ducking.master")} hint={t("settings.ducking.masterHint")}>
            <EuterpeSwitch
              label={t("settings.ducking.master")}
              checked={masterOn}
              onChange={(next) => persist({ ...draft, master_enabled: next })}
            />
          </SettingsRow>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-content-secondary">
                {t("settings.ducking.grace")}
              </span>
              <span className="text-xs tabular-nums text-content-muted">
                {t("settings.ducking.graceValue", { seconds: Math.round(draft.grace_period_seconds) })}
              </span>
            </div>
            <EuterpeSlider
              label={t("settings.ducking.grace")}
              value={draft.grace_period_seconds}
              min={0}
              max={30}
              step={1}
              disabled={!masterOn}
              onChange={(next) => persist({ ...draft, grace_period_seconds: next }, true)}
            />
            <p className="text-[11px] text-content-muted">{t("settings.ducking.graceHint")}</p>
          </div>

          <div className="rounded-md border border-surface-line bg-surface-overlay px-3 py-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs font-medium text-content-secondary">
                {t("settings.ducking.status.title")}
              </span>
              <StatusBadge tone={masterOn ? "good" : "neutral"} dot>
                {masterOn ? t("settings.ducking.status.on") : t("settings.ducking.status.off")}
              </StatusBadge>
              {masterOn &&
                (live?.active_profile_name ? (
                  <>
                    <StatusBadge tone="accent">
                      {t("settings.ducking.status.active")}: {live.active_profile_name}
                    </StatusBadge>
                    {live.in_grace && (
                      <StatusBadge tone="warn">{t("settings.ducking.status.holding")}</StatusBadge>
                    )}
                  </>
                ) : (
                  <StatusBadge tone="neutral">{t("settings.ducking.status.idle")}</StatusBadge>
                ))}
            </div>
            {masterOn && live?.trigger_app_id && (
              <p className="mt-1 text-[11px] text-content-muted">
                {t("settings.ducking.status.trigger")}: {nameOf(live.trigger_app_id)}
              </p>
            )}
          </div>
        </div>
      </ContentSurface>

      {/* Profiles: overview, editor, duplicate and delete. */}
      <ContentSurface
        title={t("settings.ducking.profiles.title")}
        description={t("settings.ducking.profiles.desc")}
        actions={
          <EuterpeButton size="sm" variant="primary" icon={<Plus size={14} />} onClick={addProfile}>
            {t("settings.ducking.profiles.add")}
          </EuterpeButton>
        }
      >
        {draft.profiles.length === 0 ? (
          <EmptyState
            icon={<Headphones size={20} />}
            title={t("settings.ducking.profiles.empty")}
          />
        ) : (
          <div className="space-y-2">
            {draft.profiles.map((profile) => {
              const editing = editingId === profile.id;
              return (
                <div
                  key={profile.id}
                  className="rounded-md border border-surface-line bg-surface-overlay p-3"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-medium text-content">
                          {profile.name}
                        </span>
                        <StatusBadge tone={profile.enabled ? "good" : "neutral"} dot>
                          {profile.enabled
                            ? t("settings.ducking.profiles.active")
                            : t("settings.ducking.profiles.disabled")}
                        </StatusBadge>
                      </div>
                      {profile.description && (
                        <p className="mt-0.5 truncate text-xs text-content-muted">
                          {profile.description}
                        </p>
                      )}
                      <p className="mt-0.5 text-[11px] text-content-muted">
                        {profile.trigger.kind === "call"
                          ? t("settings.ducking.trigger.call")
                          : t("settings.ducking.trigger.appAudio")}
                        {" · "}
                        {t("settings.ducking.reduction.value", {
                          percent: Math.round(profile.default_reduction_percent),
                        })}
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-1">
                      <EuterpeButton
                        size="sm"
                        variant="secondary"
                        icon={editing ? <Check size={14} /> : <Pencil size={14} />}
                        onClick={() => setEditingId(editing ? null : profile.id)}
                      >
                        {editing
                          ? t("settings.ducking.profiles.done")
                          : t("settings.ducking.profiles.edit")}
                      </EuterpeButton>
                      <EuterpeIconButton
                        label={t("settings.ducking.profiles.duplicate")}
                        size="sm"
                        onClick={() => duplicateProfile(profile)}
                      >
                        <Copy size={14} />
                      </EuterpeIconButton>
                      <EuterpeIconButton
                        label={t("settings.ducking.profiles.delete")}
                        size="sm"
                        variant="destructive"
                        onClick={() => deleteProfile(profile.id)}
                      >
                        <Trash2 size={14} />
                      </EuterpeIconButton>
                    </div>
                  </div>

                  {editing && (
                    <div className="mt-3 border-t border-surface-line pt-3">
                      <ProfileEditor
                        profile={profile}
                        catalogue={catalogue}
                        onChange={updateProfile}
                      />
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </ContentSurface>

      {/* Application registry: persistent identities, independent of the audio
          session, so an application stays manageable while it is closed. */}
      <ContentSurface
        title={t("settings.ducking.registry.title")}
        description={t("settings.ducking.registry.desc")}
      >
        <div className="space-y-3">
          {draft.registry.length === 0 ? (
            <p className="text-xs text-content-muted">
              {t("settings.ducking.registry.empty")}
            </p>
          ) : (
            <div className="space-y-1">
              {draft.registry.map((entry) => (
                <div
                  key={entry.app_id}
                  className="flex items-center gap-2 rounded-md px-2 py-1.5 hover:bg-surface-overlay"
                >
                  <AppAvatar name={entry.name} icon={entry.icon} />
                  <span className="min-w-0 flex-1 truncate text-xs text-content">
                    {entry.name}
                  </span>
                  <span className="hidden truncate text-[11px] text-content-muted sm:block">
                    {entry.app_id}
                  </span>
                  <EuterpeIconButton
                    label={t("settings.ducking.registry.remove")}
                    size="sm"
                    onClick={() => removeRegistryEntry(entry.app_id)}
                  >
                    <X size={14} />
                  </EuterpeIconButton>
                </div>
              ))}
            </div>
          )}

          <div className="flex items-center gap-2">
            <EuterpeSelect
              className="flex-1"
              label={t("settings.ducking.registry.addRunning")}
              placeholder={t("settings.ducking.registry.addRunning")}
              value={pendingRunning}
              options={runningOptions}
              onChange={setPendingRunning}
            />
            <EuterpeButton
              size="sm"
              icon={<Plus size={14} />}
              disabled={!pendingRunning}
              onClick={() => {
                const appId = pendingRunning;
                if (!appId) return;
                const process = running.find((entry) => appIdentity(entry) === appId);
                addRegistryEntry({
                  appId,
                  name: process?.name ?? appId,
                  icon: process?.icon ?? null,
                });
                setPendingRunning(null);
              }}
            >
              {t("settings.ducking.registry.add")}
            </EuterpeButton>
          </div>

          <div className="flex items-center gap-2">
            <EuterpeInput
              className="flex-1"
              placeholder={t("settings.ducking.registry.customPlaceholder")}
              value={customId}
              onChange={(event) => setCustomId(event.target.value)}
            />
            <EuterpeButton
              size="sm"
              icon={<Plus size={14} />}
              disabled={customId.trim() === ""}
              onClick={() => {
                const appId = customId.trim();
                if (appId === "") return;
                addRegistryEntry({ appId, name: appId, icon: null });
                setCustomId("");
              }}
            >
              {t("settings.ducking.registry.add")}
            </EuterpeButton>
          </div>
        </div>
      </ContentSurface>
    </div>
  );
}

/** The inline editor of one profile: name, trigger, default reduction, rules. */
function ProfileEditor({
  profile,
  catalogue,
  onChange,
}: {
  profile: DuckingProfile;
  catalogue: AppRef[];
  onChange: (next: DuckingProfile, throttled?: boolean) => void;
}) {
  const { t } = useTranslation();

  // Text fields are edited locally and committed on blur, so typing does not
  // write the configuration on every keystroke.
  const [name, setName] = useState(profile.name);
  const [description, setDescription] = useState(profile.description);

  useEffect(() => {
    setName(profile.name);
    setDescription(profile.description);
  }, [profile.id]);

  const kindOptions: RadioOption<TriggerKind>[] = [
    { value: "call", label: t("settings.ducking.trigger.call") },
    { value: "app_audio", label: t("settings.ducking.trigger.appAudio") },
  ];

  const modeOptions: SelectOption[] = [
    { value: "inherit", label: t("settings.ducking.mode.inherit") },
    { value: "custom", label: t("settings.ducking.mode.custom") },
    { value: "exclude", label: t("settings.ducking.mode.exclude") },
  ];

  const toggleTriggerApp = (appId: string) => {
    const apps = profile.trigger.apps.includes(appId)
      ? profile.trigger.apps.filter((entry) => entry !== appId)
      : [...profile.trigger.apps, appId];
    onChange({ ...profile, trigger: { ...profile.trigger, apps } });
  };

  const setRuleMode = (rule: ApplicationRule, type: DuckMode["type"]) => {
    const mode: DuckMode =
      type === "custom"
        ? { type: "custom", percent: Math.round(profile.default_reduction_percent) }
        : type === "exclude"
          ? { type: "exclude" }
          : { type: "inherit" };
    onChange({
      ...profile,
      rules: profile.rules.map((entry) => (entry.app_id === rule.app_id ? { ...entry, mode } : entry)),
    });
  };

  const setRulePercent = (rule: ApplicationRule, percent: number) => {
    onChange(
      {
        ...profile,
        rules: profile.rules.map((entry) =>
          entry.app_id === rule.app_id ? { ...entry, mode: { type: "custom", percent } } : entry,
        ),
      },
      true,
    );
  };

  const addableApps: SelectOption[] = catalogue
    .filter((app) => !profile.rules.some((rule) => rule.app_id === app.appId))
    .map((app) => ({ value: app.appId, label: app.name }));

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <span className="block text-xs font-medium text-content-secondary">
            {t("settings.ducking.profiles.name")}
          </span>
          <EuterpeInput
            aria-label={t("settings.ducking.profiles.name")}
            placeholder={t("settings.ducking.profiles.namePlaceholder")}
            value={name}
            onChange={(event) => setName(event.target.value)}
            onBlur={() => {
              if (name !== profile.name) onChange({ ...profile, name });
            }}
          />
        </div>
        <div className="space-y-1.5">
          <span className="block text-xs font-medium text-content-secondary">
            {t("settings.ducking.profiles.description")}
          </span>
          <EuterpeInput
            aria-label={t("settings.ducking.profiles.description")}
            placeholder={t("settings.ducking.profiles.descriptionPlaceholder")}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            onBlur={() => {
              if (description !== profile.description) onChange({ ...profile, description });
            }}
          />
        </div>
      </div>

      <SettingsRow label={t("settings.ducking.profiles.enabled")}>
        <EuterpeSwitch
          label={t("settings.ducking.profiles.enabled")}
          checked={profile.enabled}
          onChange={(next) => onChange({ ...profile, enabled: next })}
        />
      </SettingsRow>

      <div className="space-y-2">
        <span className="block text-xs font-medium text-content-secondary">
          {t("settings.ducking.trigger.kind")}
        </span>
        <EuterpeRadioGroup
          label={t("settings.ducking.trigger.kind")}
          value={profile.trigger.kind}
          onChange={(kind) => onChange({ ...profile, trigger: { ...profile.trigger, kind } })}
          options={kindOptions}
        />
      </div>

      <div className="space-y-2">
        <div>
          <span className="text-xs font-medium text-content-secondary">
            {t("settings.ducking.trigger.apps")}
          </span>
          <p className="mt-0.5 text-[11px] text-content-muted">
            {t("settings.ducking.trigger.appsHint")}
          </p>
        </div>
        {catalogue.length === 0 ? (
          <p className="text-xs text-content-muted">{t("settings.ducking.trigger.noApps")}</p>
        ) : (
          <div className="scrollbar-hidden max-h-48 space-y-1 overflow-y-auto rounded-md border border-surface-line bg-surface-raised p-1">
            {catalogue.map((app) => (
              <div
                key={app.appId}
                className="flex items-center gap-2 rounded px-2 py-1.5 hover:bg-surface-overlay"
              >
                <AppAvatar name={app.name} icon={app.icon} />
                <EuterpeCheckbox
                  label={app.name}
                  showLabel
                  checked={profile.trigger.apps.includes(app.appId)}
                  onChange={() => toggleTriggerApp(app.appId)}
                />
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-content-secondary">
            {t("settings.ducking.reduction.title")}
          </span>
          <span className="text-xs tabular-nums text-content-muted">
            {t("settings.ducking.reduction.value", {
              percent: Math.round(profile.default_reduction_percent),
            })}
          </span>
        </div>
        <EuterpeSlider
          label={t("settings.ducking.reduction.title")}
          value={profile.default_reduction_percent}
          min={0}
          max={100}
          step={1}
          onChange={(next) => onChange({ ...profile, default_reduction_percent: next }, true)}
        />
        <p className="text-[11px] text-content-muted">{t("settings.ducking.reduction.hint")}</p>
      </div>

      <div className="space-y-2">
        <div>
          <span className="text-xs font-medium text-content-secondary">
            {t("settings.ducking.rules.title")}
          </span>
          <p className="mt-0.5 text-[11px] text-content-muted">
            {t("settings.ducking.rules.hint")}
          </p>
        </div>

        {profile.rules.length === 0 && (
          <p className="text-xs text-content-muted">{t("settings.ducking.rules.empty")}</p>
        )}

        <div className="space-y-2">
          {profile.rules.map((rule) => {
            const app = catalogue.find((entry) => entry.appId === rule.app_id);
            return (
              <div
                key={rule.app_id}
                className="space-y-2 rounded-md border border-surface-line bg-surface-raised p-2"
              >
                <div className="flex items-center gap-2">
                  <AppAvatar
                    name={app?.name ?? rule.app_id}
                    icon={app?.icon ?? null}
                  />
                  <span className="min-w-0 flex-1 truncate text-xs text-content">
                    {app?.name ?? rule.app_id}
                  </span>
                  <EuterpeSelect
                    size="sm"
                    label={t("settings.ducking.rules.title")}
                    value={rule.mode.type}
                    options={modeOptions}
                    onChange={(type) => setRuleMode(rule, type as DuckMode["type"])}
                    className="w-36 shrink-0"
                  />
                  <EuterpeIconButton
                    label={t("settings.ducking.rules.remove")}
                    size="sm"
                    onClick={() =>
                      onChange({
                        ...profile,
                        rules: profile.rules.filter((entry) => entry.app_id !== rule.app_id),
                      })
                    }
                  >
                    <X size={14} />
                  </EuterpeIconButton>
                </div>
                {rule.mode.type === "custom" && (
                  <div className="flex items-center gap-2">
                    <EuterpeSlider
                      label={t("settings.ducking.mode.custom")}
                      value={rule.mode.percent}
                      min={0}
                      max={100}
                      step={1}
                      onChange={(next) => setRulePercent(rule, next)}
                    />
                    <span className="w-10 shrink-0 text-right text-xs tabular-nums text-content-muted">
                      {t("settings.ducking.reduction.value", { percent: Math.round(rule.mode.percent) })}
                    </span>
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {addableApps.length > 0 && (
          <EuterpeSelect
            label={t("settings.ducking.rules.add")}
            placeholder={t("settings.ducking.rules.add")}
            value={null}
            options={addableApps}
            onChange={(appId) =>
              onChange({
                ...profile,
                rules: [...profile.rules, { app_id: appId, enabled: true, mode: { type: "inherit" } }],
              })
            }
          />
        )}
      </div>
    </div>
  );
}
