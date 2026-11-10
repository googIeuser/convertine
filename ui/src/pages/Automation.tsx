import { displayText } from '../lib/displayPaths';
import { localizeMessage } from '../lib/messages';
import PageHeading from '../components/PageHeading';
import { profileLabel } from '../lib/profiles';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { tr as t } from '../i18n';
import type { Workspace } from '../hooks/useWorkspace';
import type { Profile } from '../lib/profiles';
import Dropdown from '../components/Dropdown';
type Rule = { id: number; name: string; folder: string; profile: string; enabled: boolean };
type Activity = {
  id: number;
  rule_id: number;
  path: string;
  message: string;
  job_id: number | null;
  time: string;
};
type Status = { rule_id: number; state: string; message: string };
export default function Automation({ w }: { w: Workspace }) {
  const [statuses, setStatuses] = useState<Status[]>([]),
    [editing, setEditing] = useState<Rule | null>(null);
  const [rows, setRows] = useState<Rule[]>([]),
    [profiles, setProfiles] = useState<Profile[]>([]),
    [activity, setActivity] = useState<Activity[]>([]),
    [name, setName] = useState(''),
    [folder, setFolder] = useState(''),
    [profile, setProfile] = useState('');
  const refresh = () =>
    Promise.all([
      invoke<Rule[]>('automations_list').then(setRows),
      invoke<Status[]>('automation_status').then(setStatuses),
      invoke<Activity[]>('automation_activity').then(setActivity),
    ]).catch(w.fail);
  useEffect(() => {
    void invoke<Profile[]>('profiles_list')
      .then((p) => {
        const available = p.filter((p) => p.output_dir);
        setProfiles(available);
        setProfile(available[0]?.name ?? '');
      })
      .catch(w.fail);
    void refresh();
    const timer = setInterval(() => void refresh(), 1500);
    return () => clearInterval(timer);
  }, []);
  const save = (rule: Rule) =>
    invoke('automation_save', { rule })
      .then(() => refresh())
      .catch(w.fail);
  return (
    <>
      <PageHeading w={w}>
        <div>
          <h1>{t.nav[5]}</h1>
          <p>{t.watchIntro}</p>
        </div>
      </PageHeading>
      <section className="settings-card">
        <label>
          {t.watchName}
          <input aria-label={t.watchName} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label>
          {t.watchFolder}
          <input
            aria-label={t.watchFolder}
            value={folder}
            onChange={(e) => setFolder(e.target.value)}
          />
        </label>
        <Dropdown
          label={t.profileName}
          value={profile}
          onChange={setProfile}
          items={profiles.map((p) => ({ value: p.name, label: profileLabel(p) }))}
        />
        <p>{t.watchOutputRequired}</p>
        <button
          className="button primary"
          disabled={!name || !folder || !profile}
          onClick={() => {
            void save({
              id: editing?.id ?? 0,
              name,
              folder,
              profile,
              enabled: editing?.enabled ?? false,
            });
            setEditing(null);
          }}
        >
          {editing ? t.watchSave : t.watchCreate}
        </button>
        {editing && (
          <button
            className="button quiet"
            onClick={() => {
              setEditing(null);
              setName('');
              setFolder('');
              setProfile(profiles[0]?.name ?? '');
            }}
          >
            {t.cancel}
          </button>
        )}
      </section>
      {rows.map((r) => (
        <article className="engine-card" data-rule={r.name} key={r.id}>
          <h3>{r.name}</h3>
          <p>
            {displayText(r.folder)} ·{' '}
            {profileLabel(
              profiles.find((p) => p.name === r.profile) ?? { name: r.profile, builtin: false },
            )}
          </p>
          <p role="status">{localizeMessage(statuses.find((s) => s.rule_id === r.id)?.message)}</p>
          <button
            className="button quiet"
            onClick={() => {
              setEditing(r);
              setName(r.name);
              setFolder(r.folder);
              setProfile(r.profile);
            }}
          >
            {t.watchEdit}
          </button>
          <button
            className="button quiet"
            onClick={() =>
              void invoke('automation_delete', { id: r.id }).then(refresh).catch(w.fail)
            }
          >
            {t.profileDelete}
          </button>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={r.enabled}
              onChange={(e) => void save({ ...r, enabled: e.target.checked })}
            />
            {t.watchEnable}
          </label>
        </article>
      ))}
      <section className="settings-card">
        <h2>{t.watchActivity}</h2>
        {activity.map((a) => (
          <p key={a.id}>
            {a.time} · {displayText(a.path)} · {localizeMessage(a.message)}
            {a.job_id ? ` · #${a.job_id}` : ''}
          </p>
        ))}
      </section>
    </>
  );
}
