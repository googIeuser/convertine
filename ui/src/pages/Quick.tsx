import { localizeMessage } from '../lib/messages';
import BrandMark from '../components/BrandMark';
import { profileLabel } from '../lib/profiles';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { tr as t } from '../i18n';
import type { Workspace } from '../hooks/useWorkspace';
import { profileAvailable, type Profile } from '../lib/profiles';
import type { Format } from '../model';
import Dropdown from '../components/Dropdown';
import VirtualList from '../components/VirtualList';
export default function Quick({ w }: { w: Workspace }) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    const drain = async () => {
      try {
        const files = await invoke<string[]>('quick_files');
        const overflow = await invoke<string | null>('quick_status');
        if (overflow) w.fail(overflow);
        if (alive && files.length) await w.addPaths(files);
      } catch (e) {
        w.fail(e);
      }
    };
    void listen('quick-files', () => void drain()).then((f) => {
      if (alive) {
        off = f;
        void drain();
      } else f();
    });
    void invoke<Profile[]>('profiles_list').then(setProfiles).catch(w.fail);
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  return (
    <main className="quick-panel">
      <header>
        <div className="quick-brand">
          <BrandMark />
          <h1>{t.quickTitle}</h1>
        </div>
        <button className="button quiet" onClick={() => void invoke('show_main').catch(w.fail)}>
          {t.quickMain}
        </button>
      </header>
      {w.startupNotice && <p role="status">{t.preferencesRecovered}</p>}
      {w.preferenceWarnings.length > 0 && (
        <p role="status">{w.preferenceWarnings.map(localizeMessage).join(' · ')}</p>
      )}
      {w.error && <p role="alert">{localizeMessage(w.error)}</p>}
      <p>{t.losslessNotice}</p>
      <button className="button" onClick={() => void w.pick()}>
        {t.files}
      </button>
      <button
        className="button quiet"
        onClick={() =>
          void invoke('quick_reset')
            .then(() => {
              w.setFiles([]);
              w.setError('');
            })
            .catch(w.fail)
        }
      >
        {t.clear}
      </button>
      <VirtualList
        items={w.files}
        row={(f) => (
          <div className="quick-file">
            <strong title={f.path}>{f.path.replace(/^.*[\\/]/, '')}</strong>
            <span>
              {f.info?.format.toUpperCase()} {f.info?.width} × {f.info?.height}
            </span>
            {f.error && <small>{localizeMessage(f.error)}</small>}
          </div>
        )}
      />
      <Dropdown
        label={t.target}
        value={w.target}
        onChange={(v) => {
          w.applyProfile(null);
          w.setTarget(v as Format);
        }}
        items={w.targets.map((f) => ({ value: f, label: f.toUpperCase() }))}
      />
      <div className="engine-actions">
        {profiles
          .filter((p) => profileAvailable(p, w.files))
          .map((p) => (
            <button className="button quiet" key={p.name} onClick={() => w.applyProfile(p)}>
              {profileLabel(p)}
            </button>
          ))}
      </div>
      {w.activeProfile && <p>{profileLabel(w.activeProfile)}</p>}
      <button
        className="button primary"
        disabled={!w.files.length || w.busy || w.adding || !w.targets.includes(w.target)}
        onClick={() => void w.submit()}
      >
        {t.quickConvert}
      </button>
      <section aria-label={t.nav[2]}>
        {w.queue.data.rows.slice(0, 10).map((j) => (
          <p key={j.id}>
            #{j.id} · {t.states[j.state as keyof typeof t.states] ?? j.state} · {j.progress}%{' '}
            {localizeMessage(j.error)}
          </p>
        ))}
      </section>
    </main>
  );
}
