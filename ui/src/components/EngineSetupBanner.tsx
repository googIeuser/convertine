import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useState } from 'react';
import { tr as t } from '../i18n';
import { setupBanner, type SetupStatus } from '../lib/engines';

/** Progress of the automatic engine setup the app runs at launch. */
export default function EngineSetupBanner() {
  const [status, setStatus] = useState<SetupStatus | null>(null);
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    void listen<SetupStatus>('engine-setup', ({ payload }) => setStatus(payload)).then((stop) => {
      if (alive) off = stop;
      else stop();
    });
    invoke<SetupStatus>('engine_setup_status')
      .then((s) => {
        if (alive) setStatus(s);
      })
      .catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  const banner = setupBanner(status);
  if (!banner) return null;
  if (banner.kind === 'running')
    return (
      <p className="notice" role="status">
        {t.engineSetupRunning} {banner.name} {banner.percent}% · {banner.index}/{banner.count}
      </p>
    );
  return (
    <div className="notice" role="status">
      {t.engineSetupFailed} {banner.names.join(', ')}. {t.engineSetupHint}{' '}
      <button
        type="button"
        className="button"
        onClick={() => void invoke('engine_setup_retry').catch(() => {})}
      >
        {t.engineSetupRetry}
      </button>
    </div>
  );
}
