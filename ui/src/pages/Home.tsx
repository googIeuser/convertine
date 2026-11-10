import PageHeading from '../components/PageHeading';
import { FileImage, Plus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { tr as t, currentLanguage } from '../i18n';
import { displayText } from '../lib/displayPaths';
import { localizeMessage } from '../lib/messages';
import {
  homeFlows,
  rankUsage,
  formatLabel,
  relativeTime,
  requiredEngine,
  type HomeData,
  type HomeFlow,
} from '../lib/home';
import { name } from '../model';
import { pretty } from '../lib/format';
import FileActions from '../components/FileActions';
import type { Workspace } from '../hooks/useWorkspace';
export default function Home({ w }: { w: Workspace }) {
  const [data, setData] = useState<HomeData>({ usage: [], last: null, engines: {} });
  useEffect(() => {
    let active = true;
    void invoke<HomeData>('home_data')
      .then((value) => {
        if (active) setData(value);
      })
      .catch(w.fail);
    return () => {
      active = false;
    };
  }, [w.queue.data]);
  return <HomeContent w={w} data={data} />;
}
export function HomeContent({ w, data }: { w: Workspace; data: HomeData }) {
  const recent = data.last;
  const now = Math.floor(Date.now() / 1000);
  const frequent = rankUsage(data.usage, now);
  const select = (flow: HomeFlow) => {
    if (flow.engine && !data.engines[flow.engine]) w.openEngines();
    else void w.startHomeFlow(flow);
  };
  return (
    <>
      <PageHeading w={w}>
        <div className="hero">
          <h1>{t.homeTitle}</h1>
          <p>{t.homeDescription}</p>
        </div>
      </PageHeading>
      <section className={'drop-zone ' + (w.drag ? 'drag' : '')}>
        <div className="drop-art">
          <div className="paper paper-back" />
          <div className="paper paper-front">
            <FileImage size={28} />
          </div>
          <span className="drop-plus">
            <Plus size={16} />
          </span>
        </div>
        <h2>{t.drop}</h2>
        <p>{t.dropSub}</p>
        <div className="button-group">
          <FileActions pick={w.pick} primary />
        </div>
      </section>
      {recent && (
        <section className="settings-card recent-conversion" data-home-last="true">
          <h2>{t.lastConversion}</h2>
          <strong>{displayText(name(recent.job.request.inputs[0] ?? ''))}</strong>
          <p>
            {recent.source
              ? formatLabel(recent.source)
              : name(recent.job.request.inputs[0] ?? '')
                  .split('.')
                  .at(-1)
                  ?.toUpperCase() || t.source}{' '}
            → {formatLabel(recent.job.request.to)} ·{' '}
            {recent.job.result
              ? pretty(recent.job.result.input_bytes) +
                ' → ' +
                pretty(recent.job.result.output_bytes)
              : '—'}{' '}
            · {relativeTime(recent.finished_at, now, currentLanguage())} ·{' '}
            {t.states[recent.job.state as keyof typeof t.states]}
          </p>
          {recent.job.error && (
            <p>
              {localizeMessage(recent.job.error).slice(0, 160)}
              {localizeMessage(recent.job.error).length > 160 ? '…' : ''}
            </p>
          )}
          <div className="button-group">
            {recent.job.state === 'done' && recent.job.result && (
              <>
                <button
                  className="button"
                  onClick={() =>
                    void invoke('open_output', { id: recent.job.id, reveal: false }).catch(w.fail)
                  }
                >
                  {t.openOutput}
                </button>
                <button
                  className="button"
                  onClick={() =>
                    void invoke('open_output', { id: recent.job.id, reveal: true }).catch(w.fail)
                  }
                >
                  {t.showOutputFolder}
                </button>
              </>
            )}
            <button className="button tonal" onClick={() => void w.repeatJob(recent)}>
              {t.convertAgain}
            </button>
          </div>
        </section>
      )}
      {frequent.length > 0 && (
        <section className="home-section" data-home-frequent="true">
          <h2>{t.frequentConversions}</h2>
          <div className="home-frequency-grid">
            {frequent.map((r) => (
              <button
                className="feature-card"
                key={r.source + '-' + r.target}
                onClick={() =>
                  select({
                    id: 'usage',
                    sources: [r.source],
                    target: r.target,
                    engine: requiredEngine(r.source, r.target),
                  })
                }
              >
                <h3>
                  {formatLabel(r.source)} → {formatLabel(r.target)}
                </h3>
                <p>
                  {r.count} · {relativeTime(r.last_used, now, currentLanguage())}
                </p>
              </button>
            ))}
          </div>
        </section>
      )}
      <section className="home-section">
        <h2>{t.recommended}</h2>
        <div className="home-flow-grid">
          {homeFlows.map((flow, i) => {
            const missing = !!flow.engine && !data.engines[flow.engine];
            return (
              <button
                className="feature-card"
                data-home-flow={flow.id}
                key={flow.id}
                onClick={() => select(flow)}
              >
                <h3>{t.flowTitles[i]}</h3>
                <p>{t.flowDescriptions[i]}</p>
                {missing && (
                  <span className="flow-engine-hint">
                    {t.installForFlow} ·{' '}
                    {flow.engine === 'libreoffice'
                      ? 'LibreOffice'
                      : flow.engine === 'pdfium'
                        ? 'PDFium'
                        : 'FFmpeg'}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </section>
    </>
  );
}
