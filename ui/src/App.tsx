import { useFocusVisibility } from './hooks/useFocusVisibility';
import { localizeMessage } from './lib/messages';
import { getCurrentWindow } from '@tauri-apps/api/window';
import Quick from './pages/Quick';
import { Upload, X } from 'lucide-react';
import { useWorkspace } from './hooks/useWorkspace';
import { useUpdates } from './hooks/useUpdates';
import { tr as t, useLanguage } from './i18n';
import Sidebar from './layout/Sidebar';
import EngineSetupBanner from './components/EngineSetupBanner';
import Automation from './pages/Automation';
import Convert from './pages/Convert';
import Home from './pages/Home';
import Jobs from './pages/Jobs';
import Presets from './pages/Presets';
import Settings from './pages/Settings';
export default function App() {
  useLanguage();
  useFocusVisibility();
  const w = useWorkspace();
  const { page, error, setError, drag } = w;
  const quick = getCurrentWindow().label === 'quick';
  const updates = useUpdates(!quick && !import.meta.env.DEV && !!w.savedPreferences?.auto_update);
  if (quick) return <Quick w={w} />;
  return (
    <div className="shell">
      <Sidebar page={page} setPage={w.setPage} activeCount={w.queue.activeCount} />
      <div className="main">
        {page !== 6 && w.savedPreferences?.auto_update && updates.release?.update_available && (
          <div className="notice" role="status">
            {t.updateAvailable} {updates.release.tag_name}{' '}
            <button type="button" className="button" onClick={() => w.setPage(6)}>
              {t.updatesLabel}
            </button>
          </div>
        )}
        <EngineSetupBanner />
        {w.startupNotice && (
          <p className="notice" role="status">
            {t.preferencesRecovered}
          </p>
        )}
        {w.preferenceWarnings.length > 0 && (
          <p className="notice" role="status">
            {w.preferenceWarnings.map(localizeMessage).join(' · ')}
          </p>
        )}
        {w.batchNotice > 0 && (
          <p className="notice" role="status">
            {w.batchNotice} {t.filesSkipped}
          </p>
        )}
        {error && (
          <div className="error-banner" role="alert">
            <span>
              {t.error}: {localizeMessage(error)}
            </span>
            <button className="icon-button" onClick={() => setError('')} aria-label={t.remove}>
              <X size={16} />
            </button>
          </div>
        )}
        <main>
          {page === 0 && <Home w={w} />} {page === 1 && <Convert w={w} />}{' '}
          {(page === 2 || page === 3) && <Jobs w={w} />} {page === 4 && <Presets w={w} />}{' '}
          {page === 5 && <Automation w={w} />} {page === 6 && <Settings w={w} updates={updates} />}
        </main>
      </div>
      {drag && (
        <div className="drag-overlay">
          <Upload size={38} />
          <h2>{t.drop}</h2>
        </div>
      )}
    </div>
  );
}
