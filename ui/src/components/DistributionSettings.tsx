import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { tr as t, type Language } from '../i18n';
import type { Workspace } from '../hooks/useWorkspace';
import type { Preferences } from '../lib/preferences';
import Dropdown from './Dropdown';
import PreferenceRow, { NumberField, PreferenceToggle } from './PreferenceRow';

export default function DistributionSettings({ w, portable }: { w: Workspace; portable: boolean }) {
  const [clearing, setClearing] = useState(false);
  const [usageMessage, setUsageMessage] = useState('');
  const p = w.preferences;
  if (!p) return null;

  const set = <K extends keyof Preferences>(key: K, value: Preferences[K]) =>
    w.setPreferences((old) => (old ? { ...old, [key]: value } : old));

  return (
    <>
      <section className="preferences">
        <h2>{t.generalSection}</h2>
        <PreferenceRow title={t.language}>
          <Dropdown
            label="Language"
            value={p.language}
            items={[
              { value: 'en', label: 'English' },
              { value: 'tr', label: 'Türkçe' },
            ]}
            onChange={(lang) => w.setUiLanguage(lang as Language)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.startup} hint={portable ? t.portable : undefined}>
          <PreferenceToggle
            disabled={portable}
            checked={p.startup}
            aria-label={t.startup}
            onChange={(checked) => set('startup', checked)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.startHidden} hint={t.startupHint}>
          <PreferenceToggle
            disabled={portable || !p.startup}
            checked={p.start_hidden}
            aria-label={t.startHidden}
            onChange={(checked) => set('start_hidden', checked)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.notifications}>
          <PreferenceToggle
            checked={p.notifications}
            aria-label={t.notifications}
            onChange={(checked) => set('notifications', checked)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.autoUpdate} hint={t.autoUpdateHint}>
          <PreferenceToggle
            checked={p.auto_update ?? true}
            aria-label={t.autoUpdate}
            onChange={(checked) => set('auto_update', checked)}
          />
        </PreferenceRow>
      </section>

      <section className="preferences">
        <h2>{t.preferences}</h2>
        <PreferenceRow title={t.output} hint={t.outputHint}>
          <input
            type="text"
            className="folder-input"
            aria-label={t.output}
            value={p.output_dir ?? ''}
            placeholder={t.autoOutput}
            onChange={(e) => set('output_dir', e.target.value || null)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.tempFolder} hint={t.tempFolderHint}>
          <input
            type="text"
            className="folder-input"
            aria-label={t.tempFolder}
            value={p.temp_dir ?? ''}
            onChange={(e) => set('temp_dir', e.target.value || null)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.conflict}>
          <Dropdown
            label={t.conflict}
            value={p.conflict}
            items={['rename', 'skip', 'overwrite'].map((value) => ({
              value,
              label: t[value as 'rename' | 'skip' | 'overwrite'],
            }))}
            onChange={(v) => set('conflict', v as Preferences['conflict'])}
          />
        </PreferenceRow>
        <PreferenceRow title={t.keepStructure}>
          <PreferenceToggle
            checked={p.keep_structure}
            aria-label={t.keepStructure}
            onChange={(checked) => set('keep_structure', checked)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.quality}>
          <NumberField
            value={p.codec.quality}
            min={1}
            max={100}
            label={t.quality}
            onChange={(n) => set('codec', { ...p.codec, quality: n })}
          />
        </PreferenceRow>
        <PreferenceRow title={t.effort} hint={t.effortHint}>
          <NumberField
            value={p.codec.effort}
            min={1}
            max={9}
            label={t.effort}
            onChange={(n) => set('codec', { ...p.codec, effort: n })}
          />
        </PreferenceRow>
        <PreferenceRow title={t.metadataMode}>
          <Dropdown
            label={t.metadataMode}
            value={p.codec.metadata ?? 'keep'}
            items={[
              { value: 'keep', label: t.metadataKeep },
              { value: 'strip', label: t.metadataStrip },
            ]}
            onChange={(mode) => set('codec', { ...p.codec, metadata: mode as 'keep' | 'strip' })}
          />
        </PreferenceRow>
        <PreferenceRow title={t.currentDefaults} hint={t.currentDefaultsHint}>
          <button className="button" type="button" onClick={() => set('codec', w.options)}>
            {t.copyLabel}
          </button>
        </PreferenceRow>
      </section>

      <section className="preferences">
        <h2>{t.performanceSection}</h2>
        <PreferenceRow title={t.concurrency} hint={t.concurrencyHint} className="concurrency-row">
          <Dropdown
            label={t.concurrency}
            value={String(w.concurrency)}
            items={Array.from({ length: w.catalog.max_workers }, (_, i) => ({
              value: String(i + 1),
              label: String(i + 1),
            }))}
            onChange={(v) => w.setConcurrency(Number(v))}
          />
        </PreferenceRow>
        <PreferenceRow title={t.cpu} hint={t.cpuHint}>
          <NumberField
            value={p.cpu_percent}
            min={10}
            max={100}
            label={t.cpu}
            onChange={(n) => set('cpu_percent', n)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.memory} hint={t.memoryHint}>
          <NumberField
            value={p.memory_mib}
            min={16}
            max={4096}
            label={t.memory}
            onChange={(n) => set('memory_mib', n)}
          />
        </PreferenceRow>
        <PreferenceRow title={t.hardware} hint={t.hardwareHint}>
          <PreferenceToggle
            checked={p.hardware}
            aria-label={t.hardware}
            onChange={(checked) => set('hardware', checked)}
          />
        </PreferenceRow>
      </section>

      <section className="preferences">
        <h2>{t.historySection}</h2>
        <PreferenceRow title={t.clearUsage} hint={t.clearUsageHint}>
          <div>
            <button
              className="button"
              disabled={clearing}
              onClick={() => {
                setClearing(true);
                void invoke('usage_clear')
                  .then(() => setUsageMessage(t.usageCleared))
                  .catch(w.fail)
                  .finally(() => setClearing(false));
              }}
            >
              {t.clearUsage}
            </button>
            {usageMessage && <p role="status">{usageMessage}</p>}
          </div>
        </PreferenceRow>
        <PreferenceRow title={t.retentionDays} hint={t.retentionHint}>
          <NumberField
            value={p.retention.days}
            min={1}
            max={3650}
            label={t.retentionDays}
            onChange={(n) => set('retention', { ...p.retention, days: n })}
          />
        </PreferenceRow>
        <PreferenceRow title={t.retentionRows}>
          <NumberField
            value={p.retention.max_terminal}
            min={1}
            max={1000000}
            label={t.retentionRows}
            onChange={(n) => set('retention', { ...p.retention, max_terminal: n })}
          />
        </PreferenceRow>
      </section>
    </>
  );
}
