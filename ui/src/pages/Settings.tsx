import { displayText } from '../lib/displayPaths';
import PageHeading from '../components/PageHeading';
import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { Check, Moon, Sun } from 'lucide-react';
import { useEffect, useState } from 'react';
import DistributionSettings from '../components/DistributionSettings';
import Engines from '../components/Engines';
import PreferenceRow, { PreferenceToggle } from '../components/PreferenceRow';
import { settingsDirty } from '../lib/preferences';
import { colorRoles, seeds } from '../lib/theme';
import type { Workspace } from '../hooks/useWorkspace';
import { useUpdates, type Updates } from '../hooks/useUpdates';
import { tr as t } from '../i18n';

export default function Settings({ w, updates }: { w: Workspace; updates?: Updates }) {
  const localUpdates = useUpdates(false);
  const { release, checking, installing, check, install } = updates ?? localUpdates;
  const [desktop, setDesktop] = useState({ explorer: false, shortcut: '', portable: false });
  const [shortcut, setShortcut] = useState('');
  const [showEngines, setShowEngines] = useState(w.enginesRequested);
  useEffect(() => {
    if (w.enginesRequested) {
      setShowEngines(true);
      w.setEnginesRequested(false);
      requestAnimationFrame(() =>
        document.getElementById('engine-settings')?.scrollIntoView({ block: 'start' }),
      );
    }
  }, [w.enginesRequested]);
  const [includePaths, setIncludePaths] = useState(false);
  const [details, setDetails] = useState('');
  const [busy, setBusy] = useState(false);
  const [saveMessage, setSaveMessage] = useState('');

  useEffect(() => {
    void invoke<{ explorer: boolean; shortcut: string; portable: boolean }>('desktop_settings')
      .then((v) => {
        setDesktop(v);
        setShortcut(v.shortcut);
      })
      .catch(w.fail);
  }, []);

  const [saving, setSaving] = useState(false);
  const [reportMessage, setReportMessage] = useState('');

  const current = w.preferences
    ? { ...w.preferences, theme: w.theme, accent: w.accent, jobs: w.concurrency }
    : null;
  const dirty = settingsDirty(current, w.savedPreferences);
  useEffect(() => setSaveMessage(''), [w.preferences, w.theme, w.accent, w.concurrency]);

  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    setReportMessage('');
    try {
      await f();
    } catch (e) {
      w.fail(e);
    } finally {
      setBusy(false);
    }
  };

  const handleSave = async () => {
    const p = w.preferences;
    if (!p) return;
    setSaving(true);
    try {
      const next = await w.savePreferences(p);
      w.setOptions(next.codec);
      w.setOutput(next.output_dir ?? '');
      w.setConflict(next.conflict);
      setSaveMessage(t.saved);
    } catch (e) {
      w.fail(e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="settings-page">
      <PageHeading w={w}>
        <div>
          <h1>{t.nav[6]}</h1>
          <p>{t.settingsSub}</p>
        </div>
      </PageHeading>

      <div className="settings-cards">
        <DistributionSettings w={w} portable={desktop.portable} />

        <section className="preferences">
          <h2>{t.desktopIntegration}</h2>
          <PreferenceRow
            title={t.explorerMenu}
            hint={desktop.portable ? t.portable : t.classicMenuOnly}
          >
            <PreferenceToggle
              disabled={desktop.portable}
              checked={desktop.explorer}
              aria-label={t.explorerMenu}
              onChange={(enabled) => {
                void invoke('explorer_set', { enabled })
                  .then(() => setDesktop((v) => ({ ...v, explorer: enabled })))
                  .catch(w.fail);
              }}
            />
          </PreferenceRow>
          <PreferenceRow title={t.shortcutLabel} hint={t.shortcutHint}>
            <div className="shortcut-group">
              <input
                type="text"
                aria-label={t.shortcutLabel}
                value={shortcut}
                placeholder="Ctrl+Shift+Y"
                onChange={(e) => setShortcut(e.target.value)}
              />
              <button
                className="button"
                type="button"
                onClick={() =>
                  void invoke('shortcut_set', { shortcut })
                    .then(() => setDesktop((v) => ({ ...v, shortcut })))
                    .catch(w.fail)
                }
              >
                {t.shortcutSave}
              </button>
            </div>
          </PreferenceRow>
          <PreferenceRow title={t.quickTitle} hint={t.quickHint}>
            <button
              className="button"
              type="button"
              onClick={() =>
                void invoke('quick_open', { paths: w.files.map((f) => f.path) }).catch(w.fail)
              }
            >
              {t.openLabel}
            </button>
          </PreferenceRow>
        </section>

        <section className="preferences">
          <h2>{t.appearance}</h2>
          <PreferenceRow title={t.themeLabel}>
            <div className="segmented">
              {['dark', 'light'].map((v) => (
                <button
                  key={v}
                  type="button"
                  aria-pressed={w.theme === v}
                  className={w.theme === v ? 'selected' : ''}
                  onClick={() => w.setTheme(v as 'dark' | 'light')}
                >
                  {v === 'dark' ? <Moon size={16} /> : <Sun size={16} />}{' '}
                  {v === 'dark' ? t.dark : t.light}
                </button>
              ))}
            </div>
          </PreferenceRow>
          <PreferenceRow title={t.accent}>
            <div className="swatches">
              {seeds.map((c, index) => (
                <button
                  key={c}
                  aria-label={t.seedNames[index]}
                  aria-pressed={w.accent.toLowerCase() === c.toLowerCase()}
                  style={{
                    background: colorRoles(c, w.theme === 'dark')['--primary'],
                    color: colorRoles(c, w.theme === 'dark')['--on-primary'],
                  }}
                  onClick={() => w.setAccent(c)}
                >
                  {w.accent.toLowerCase() === c.toLowerCase() && <Check size={17} />}
                </button>
              ))}
            </div>
          </PreferenceRow>
        </section>

        <section className="preferences" id="engine-settings">
          <h2>{t.engines}</h2>
          <PreferenceRow title={t.extraEngines} hint={t.engineLazy}>
            <button
              className="button"
              type="button"
              aria-expanded={showEngines}
              onClick={() => setShowEngines(!showEngines)}
            >
              {showEngines ? t.hideLabel : t.showLabel}
            </button>
          </PreferenceRow>
          {showEngines && <Engines fail={w.fail} />}
        </section>

        <section className="preferences">
          <h2>{t.diagnostics}</h2>
          <PreferenceRow title={t.includePaths} hint={t.diagnosticHint}>
            <PreferenceToggle
              checked={includePaths}
              aria-label={t.includePaths}
              onChange={setIncludePaths}
            />
          </PreferenceRow>
          <PreferenceRow title={t.logsAndReport}>
            <div className="button-row">
              {reportMessage && (
                <span role="status" className="settings-status">
                  {reportMessage}
                </span>
              )}
              <button
                className="button"
                type="button"
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    const output = await save({
                      defaultPath: 'Convertine-report.zip',
                      filters: [{ name: 'ZIP', extensions: ['zip'] }],
                    });
                    if (output) {
                      await invoke('error_report', { output, includePaths });
                      setReportMessage(t.saved);
                    }
                  })
                }
              >
                {t.report}
              </button>
              <button
                className="button"
                type="button"
                disabled={busy}
                onClick={() => void run(async () => setDetails(await invoke<string>('log_read')))}
              >
                {t.logs}
              </button>
              <button
                className="button"
                type="button"
                disabled={busy}
                onClick={() =>
                  void run(async () =>
                    setDetails(JSON.stringify(await invoke('diagnostics'), null, 2)),
                  )
                }
              >
                {t.versions}
              </button>
            </div>
          </PreferenceRow>
          {details && <pre className="diagnostic-log">{displayText(details)}</pre>}
          <PreferenceRow title={t.updatesLabel} hint={t.updateHint}>
            <div className="update-controls">
              {release && !release.update_available && (
                <span role="status" className="update-status">
                  {t.upToDate}
                </span>
              )}
              {release?.update_available && release.installable && (
                <button
                  className="button primary"
                  type="button"
                  disabled={installing || saving || dirty || w.queue.activeCount > 0}
                  onClick={() => void install().catch(w.fail)}
                >
                  {installing ? t.updateDownloading : t.installUpdate} {release.tag_name}
                </button>
              )}
              {release?.update_available && !release.installable && (
                <button
                  className="button"
                  type="button"
                  onClick={() =>
                    void invoke('release_open', { url: release.html_url }).catch(w.fail)
                  }
                >
                  {t.releasePage}: {release.tag_name}
                </button>
              )}
              <button
                className="button"
                type="button"
                disabled={checking || installing}
                onClick={() => void check().catch(w.fail)}
              >
                {t.checkUpdates}
              </button>
            </div>
          </PreferenceRow>
        </section>
      </div>

      <div className="settings-footer" hidden={!dirty && !saving && !saveMessage}>
        {saveMessage && (
          <span role="status" className="settings-status">
            {saveMessage}
          </span>
        )}
        <button
          className="button primary"
          type="button"
          disabled={saving || !dirty}
          onClick={() => void handleSave()}
        >
          {t.saveSettings}
        </button>
      </div>
    </div>
  );
}
