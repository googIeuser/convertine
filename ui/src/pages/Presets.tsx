import { displayText } from '../lib/displayPaths';
import PageHeading from '../components/PageHeading';
import { profileLabel } from '../lib/profiles';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { tr as t } from '../i18n';
import { defaults, type Format } from '../model';
import { parseFilters, profileAvailable, profileDraft, type Profile } from '../lib/profiles';
import type { Workspace } from '../hooks/useWorkspace';
import Dropdown from '../components/Dropdown';
type ImportPreview = {
  entries: { profile: Profile; collision: boolean; unc: boolean; overwrite: boolean }[];
};
export default function Presets({ w }: { w: Workspace }) {
  const [editing, setEditing] = useState<Profile | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null),
    [policy, setPolicy] = useState('rename'),
    [confirmed, setConfirmed] = useState(false);
  const [rows, setRows] = useState<Profile[]>([]),
    [name, setName] = useState(''),
    [filters, setFilters] = useState('png'),
    [to, setTo] = useState<Format>('webp'),
    [targets, setTargets] = useState<Format[]>([]),
    [naming, setNaming] = useState('{stem}'),
    [transfer, setTransfer] = useState('');
  const refresh = () => invoke<Profile[]>('profiles_list').then(setRows).catch(w.fail);
  useEffect(() => {
    void refresh();
  }, []);
  // Typing goes through a local parser: half-typed or unknown names ("j", "PNG",
  // "jpg") never reach the backend as invalid enum values.
  const parsed = parseFilters(filters);
  const formatsKey = parsed.formats.join(',');
  useEffect(() => {
    let alive = true;
    const formats = formatsKey ? (formatsKey.split(',') as Format[]) : [];
    if (!formats.length) {
      setTargets([]);
      return;
    }
    void invoke<Format[]>('profile_targets', { filters: formats })
      .then((v) => {
        if (alive) {
          setTargets(v);
          if (!v.includes(to) && v.length) setTo(v[0]);
        }
      })
      .catch((e) => {
        if (alive) {
          setTargets([]);
          w.fail(e);
        }
      });
    return () => {
      alive = false;
    };
  }, [formatsKey]);
  const save = async () => {
    try {
      if (
        !editing &&
        rows.some((p) => p.name.toLocaleLowerCase() === name.trim().toLocaleLowerCase())
      )
        throw new Error(t.profileExists);
      if (parsed.unknown.length)
        throw new Error(t.profileUnknownFormats + parsed.unknown.join(', '));
      await invoke('profile_save', {
        editing: !!editing,
        profile: profileDraft(
          editing,
          {
            name,
            filters: parsed.formats,
            to,
            naming,
          },
          {
            options: w.files.length ? w.options : defaults,
            output_dir: w.output || null,
            conflict: w.conflict,
          },
        ),
      });
      setName('');
      setEditing(null);
      await refresh();
    } catch (e) {
      w.fail(e);
    }
  };
  return (
    <>
      <PageHeading w={w}>
        <div>
          <h1>{t.nav[4]}</h1>
          <p>{t.profileIntro}</p>
        </div>
      </PageHeading>
      <section className="settings-card">
        <h2>{editing ? t.watchEdit : t.profileCreate}</h2>
        <label>
          {t.profileName}
          <input
            aria-label={t.profileName}
            disabled={!!editing}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <label>
          {t.profileFilters}
          <input value={filters} onChange={(e) => setFilters(e.target.value)} />
        </label>
        {parsed.unknown.length > 0 && (
          <p className="subtle" role="status">
            {t.profileUnknownFormats + parsed.unknown.join(', ')}
          </p>
        )}
        <Dropdown
          label={t.target}
          value={to}
          onChange={(v) => setTo(v as Format)}
          items={targets.map((f) => ({ value: f, label: f.toUpperCase() }))}
        />
        <label>
          {t.profileNaming}
          <input value={naming} onChange={(e) => setNaming(e.target.value)} />
        </label>
        <p className="subtle">{t.profileSettings}</p>
        <button
          className="button primary"
          disabled={!name.trim() || !targets.includes(to) || parsed.unknown.length > 0}
          onClick={() => void save()}
        >
          {t.profileSave}
        </button>
        {editing && (
          <button
            className="button quiet"
            onClick={() => {
              setEditing(null);
              setName('');
            }}
          >
            {t.cancel}
          </button>
        )}
      </section>
      <div className="preset-grid">
        {rows.map((p) => (
          <article className="preset-card" key={p.name} data-profile={p.name}>
            <span className="preset-format">{p.to.toUpperCase()}</span>
            <h3>{profileLabel(p)}</h3>
            <p>
              {p.filters.join(' / ')} · {p.naming} ·{' '}
              {displayText(p.output_dir ?? t.profileDefaultFolder)} · {t.conflict}: {p.conflict}
            </p>
            <button
              className="button"
              disabled={!profileAvailable(p, w.files)}
              onClick={() => w.applyProfile(p)}
            >
              {t.usePreset}
            </button>
            {!p.builtin && (
              <button
                className="button"
                onClick={() => {
                  setEditing(p);
                  setName(p.name);
                  setFilters(p.filters.join(','));
                  setTo(p.to);
                  setNaming(p.naming);
                  document.querySelector('.main main')?.scrollTo({ top: 0, behavior: 'smooth' });
                }}
              >
                {t.watchEdit}
              </button>
            )}
            {!p.builtin && (
              <button
                className="button quiet"
                onClick={() =>
                  void invoke('profile_delete', { name: p.name }).then(refresh).catch(w.fail)
                }
              >
                {t.profileDelete}
              </button>
            )}
          </article>
        ))}
      </div>
      <section className="settings-card">
        <h2>{t.profileTransfer}</h2>
        <textarea
          aria-label={t.profileTransfer}
          value={transfer}
          onChange={(e) => {
            setTransfer(e.target.value);
            setPreview(null);
            setConfirmed(false);
          }}
        />
        <div className="engine-actions">
          <button
            className="button"
            onClick={() =>
              void invoke<string>('profile_transfer', { json: null })
                .then((text) => {
                  setTransfer(text);
                  setPreview(null);
                  setConfirmed(false);
                })
                .catch(w.fail)
            }
          >
            {t.profileExport}
          </button>
          <button
            className="button"
            disabled={
              !preview ||
              (!confirmed &&
                preview.entries.some(
                  (e) => e.unc || e.overwrite || (e.collision && policy === 'replace_confirmed'),
                ))
            }
            onClick={() =>
              void invoke<string>('profile_transfer', { json: transfer, policy, confirmed })
                .then(() => refresh())
                .catch(w.fail)
            }
          >
            {t.profileImport}
          </button>
        </div>
        <button
          className="button"
          disabled={!transfer}
          onClick={() =>
            void invoke<ImportPreview>('profile_import_preview', { json: transfer })
              .then(setPreview)
              .catch(w.fail)
          }
        >
          {t.importPreview}
        </button>
        {preview && (
          <>
            <Dropdown
              label={t.importCollision}
              value={policy}
              onChange={(v) => {
                setPolicy(v);
                setConfirmed(false);
              }}
              items={[
                { value: 'reject', label: t.importReject },
                { value: 'rename', label: t.importRename },
                { value: 'replace_confirmed', label: t.importReplace },
              ]}
            />
            {preview.entries.map((e, i) => (
              <p key={i}>
                {e.profile.name} → {e.profile.to} ·{' '}
                {displayText(e.profile.output_dir ?? t.profileDefaultFolder)} · {e.profile.conflict}{' '}
                {e.collision && t.importCollision} {e.unc && t.importNetwork}{' '}
                {e.overwrite && t.importOverwrite}
              </p>
            ))}
            <label className="checkbox">
              <input
                type="checkbox"
                checked={confirmed}
                onChange={(e) => setConfirmed(e.target.checked)}
              />
              {t.importConfirm}
            </label>
          </>
        )}
      </section>
    </>
  );
}
