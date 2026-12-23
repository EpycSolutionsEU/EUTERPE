/**
 * Profiles: capture and recall the current mixer state (faders, mute, solo and
 * routing) as a named snapshot.
 */

import { Bookmark, Play, Save, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ContentSurface, EmptyState, ErrorNote, EuterpeButton, EuterpeInput, StatusBadge } from "../../ui";
import { api } from "../../lib/api";
import { useAction, useLoader } from "../../lib/hooks";

export default function ProfilesSection() {
  const { t } = useTranslation();
  const profiles = useLoader(api.profiles);
  const action = useAction();
  const [name, setName] = useState("");

  const save = () => {
    const value = name.trim();
    if (!value) return;
    void action.run(async () => {
      await api.saveProfile(value);
      setName("");
      profiles.reload();
    });
  };

  const list = profiles.data ?? [];

  return (
    <div className="space-y-4">
      {profiles.error && <ErrorNote message={profiles.error} />}
      {action.error && <ErrorNote message={action.error} />}

      <ContentSurface title={t("profiles.saveCurrent")} description={t("profiles.saveCurrentDesc")}>
        <div className="flex flex-col gap-2 sm:flex-row sm:items-end">
          <div className="flex-1">
            <label className="mb-1 block text-xs font-medium text-content-secondary" htmlFor="profile-name">
              {t("profiles.profileName")}
            </label>
            <EuterpeInput
              id="profile-name"
              placeholder={t("profiles.placeholder")}
              value={name}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") save();
              }}
            />
          </div>
          <EuterpeButton variant="primary" disabled={!name.trim()} onClick={save}>
            <Save size={14} />
            {t("profiles.saveProfile")}
          </EuterpeButton>
        </div>
      </ContentSurface>

      <ContentSurface
        title={t("profiles.savedProfiles")}
        actions={<StatusBadge tone="neutral">{list.length}</StatusBadge>}
        description={t("profiles.savedProfilesDesc")}
      >
        {list.length === 0 ? (
          <EmptyState
            icon={<Bookmark size={22} />}
            title={t("profiles.noProfiles")}
            hint={t("profiles.noProfilesHint")}
          />
        ) : (
          <ul className="divide-y divide-surface-line">
            {list.map((profile) => (
              <li key={profile.name} className="flex items-center justify-between gap-3 py-2">
                <div className="min-w-0">
                  <div className="truncate text-xs font-medium text-content">{profile.name}</div>
                  <div className="text-[11px] text-content-muted">
                    {profile.channels.length === 1
                      ? t("profiles.channelsOne", { count: profile.channels.length })
                      : t("profiles.channelsMany", { count: profile.channels.length })}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <EuterpeButton
                    variant="primary"
                    onClick={() => void action.run(() => api.applyProfile(profile.name))}
                  >
                    <Play size={13} />
                    {t("profiles.apply")}
                  </EuterpeButton>
                  <EuterpeButton
                    variant="destructive"
                    onClick={() =>
                      void action.run(async () => {
                        await api.deleteProfile(profile.name);
                        profiles.reload();
                      })
                    }
                  >
                    <Trash2 size={13} />
                  </EuterpeButton>
                </div>
              </li>
            ))}
          </ul>
        )}
      </ContentSurface>
    </div>
  );
}
