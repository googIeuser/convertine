import { displayText } from '../lib/displayPaths';
import { localizeMessage } from '../lib/messages';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef, useState } from 'react';
import { tr as t } from '../i18n';
import {
  canInstallEngine,
  downloadPercent,
  type EnginePin,
  type EngineReport,
  type SetupStatus,
} from '../lib/engines';
import { pretty } from '../lib/format';

export default function Engines({ fail }: { fail: (error: unknown) => void }) {
  const [rows, setRows] = useState<EngineReport[]>([]);
  const [loading, setLoading] = useState(false);
  const [pin, setPin] = useState<EnginePin | null>(null);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const refresh = async () => {
    setLoading(true);
    try {
      setRows(await invoke<EngineReport[]>('engine_inventory'));
    } catch (e) {
      fail(e);
    } finally {
      setLoading(false);
    }
  };
  useEffect(() => {
    void refresh();
  }, []);
  // The launch-time setup holds the install lock: hide manual installs while it
  // runs and show each engine as soon as it lands.
  const [setupRunning, setSetupRunning] = useState(false);
  const setupInstalled = useRef(0);
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    const apply = (s: SetupStatus) => {
      if (!alive) return;
      setSetupRunning(s.running);
      if (s.installed.length > setupInstalled.current) void refresh();
      setupInstalled.current = s.installed.length;
    };
    void listen<SetupStatus>('engine-setup', ({ payload }) => apply(payload)).then((stop) => {
      if (alive) off = stop;
      else stop();
    });
    invoke<SetupStatus>('engine_setup_status')
      .then((s) => {
        setupInstalled.current = s.installed.length;
        if (alive) setSetupRunning(s.running);
      })
      .catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  useEffect(() => {
    if (pin) dialog.current?.showModal();
  }, [pin]);
  const install = async () => {
    if (!pin) return;
    const id = pin.id;
    dialog.current?.close();
    setPin(null);
    setInstalling(true);
    setProgress(0);
    let off: (() => void) | undefined;
    try {
      off = await listen<{ id: string; downloaded: number; total: number }>(
        'engine-download',
        ({ payload }) => {
          if (payload.id === id) setProgress(downloadPercent(payload.downloaded, payload.total));
        },
      );
      await invoke('engine_install', { id, acceptedLicense: true });
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      off?.();
      setInstalling(false);
    }
  };
  return (
    <section className="engines-panel" aria-label={t.engines}>
      <div className="engine-heading">
        <h2>{t.engines}</h2>
        <button className="button" disabled={loading || installing} onClick={() => void refresh()}>
          {loading ? t.engineProbing : t.engineRefresh}
        </button>
      </div>
      <p className="subtle">{t.engineIntro}</p>
      {installing && (
        <p role="status">
          {t.engineDownloading}: {progress}% · {t.engineHashBeforePublish}
        </p>
      )}
      {rows.map((engine) => (
        <article key={engine.id} className="engine-card" data-engine={engine.id}>
          <div className="engine-heading">
            <h3>{engine.name}</h3>
            <span>{engine.installed ? t.engineInstalled : t.engineMissing}</span>
          </div>
          <p>
            {engine.version ? localizeMessage(engine.version) : t.engineVersionUnknown}{' '}
            {engine.cached && <small>· {t.engineCached}</small>}
          </p>
          <dl>
            <dt>{t.enginePath}</dt>
            <dd>{displayText(engine.path ?? '—')}</dd>
            <dt>{t.engineLicense}</dt>
            <dd>{localizeMessage(engine.license)}</dd>
            <dt>{t.engineDisk}</dt>
            <dd>{pretty(engine.disk_bytes)}</dd>
            <dt>{t.engineFormats}</dt>
            <dd>{engine.formats.join(' / ')}</dd>
          </dl>
          <p className="subtle">
            {engine.install_reason
              ? localizeMessage(engine.install_reason)
              : t.engineReasons[engine.id]}
          </p>
          {engine.probe_error && (
            <p className="engine-diagnostic">{localizeMessage(engine.probe_error)}</p>
          )}
          <div className="engine-actions">
            <button
              className="button"
              onClick={() => void invoke('engine_open_site', { id: engine.id }).catch(fail)}
            >
              {t.engineOfficial}
            </button>
            {canInstallEngine(engine, installing || setupRunning) && (
              <button
                className="button"
                onClick={() =>
                  void invoke<EnginePin>('engine_manifest', { id: engine.id })
                    .then(setPin)
                    .catch(fail)
                }
              >
                {t.engineInstall}
              </button>
            )}
          </div>
        </article>
      ))}
      {installing && (
        <button
          className="button quiet"
          onClick={() => void invoke('cancel_operation', { id: 'install' }).catch(fail)}
        >
          {t.cancel}
        </button>
      )}
      <dialog
        ref={dialog}
        className="engine-license"
        aria-labelledby="engine-license-title"
        onCancel={() => setPin(null)}
      >
        {pin && (
          <>
            <h2 id="engine-license-title">{t.engineAcceptTitle}</h2>
            <p>
              {pin.id} {pin.version} · {pretty(pin.bytes)}
            </p>
            <p>{localizeMessage(pin.license)}</p>
            <p className="engine-url">{pin.license_url}</p>
            <button
              className="button"
              onClick={() => void invoke('engine_open_license', { id: pin.id }).catch(fail)}
            >
              {t.engineReadLicense}
            </button>
            <p>{t.engineConsent}</p>
            <details>
              <summary>{t.engineDownloadDetails}</summary>
              <p className="engine-url">{pin.url}</p>
              <code>SHA-256: {pin.sha256}</code>
            </details>
            <div className="engine-actions">
              <button
                className="button"
                onClick={() => {
                  dialog.current?.close();
                  setPin(null);
                }}
              >
                {t.engineBack}
              </button>
              <button className="button primary" onClick={() => void install()}>
                {t.engineAccept}
              </button>
            </div>
          </>
        )}
      </dialog>
    </section>
  );
}
