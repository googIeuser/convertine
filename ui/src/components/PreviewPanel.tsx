import { localizeMessage } from '../lib/messages';
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import type { FileInfo } from '../model';
import { pretty } from '../lib/format';
import { tr as t } from '../i18n';
type Preview = {
  info: FileInfo;
  pdf_pages: number | null;
  reason: string | null;
  data_url: string | null;
};
function usePreview(path: string | undefined) {
  const [value, setValue] = useState<Preview | null>(null),
    [error, setError] = useState('');
  useEffect(() => {
    let alive = true;
    const operationId = crypto.randomUUID();
    setValue(null);
    setError('');
    const timer = setTimeout(() => {
      if (path)
        void invoke<Preview>('file_preview', { path, operationId })
          .then((v) => {
            if (alive) setValue(v);
          })
          .catch((e) => {
            if (alive) setError(String(e));
          });
    }, 180);
    return () => {
      alive = false;
      void invoke('cancel_operation', { id: operationId }).catch(() => {});
      clearTimeout(timer);
    };
  }, [path]);
  return { value, error };
}
function Details({ value }: { value: Preview }) {
  const media = value.info.media,
    video = media?.streams.find((s) => s.codec_type === 'video'),
    audio = media?.streams.find((s) => s.codec_type === 'audio');
  return (
    <small>
      {value.info.format.toUpperCase()} · {pretty(value.info.bytes)}
      {value.info.width > 0 && ` · ${value.info.width} × ${value.info.height}`}
      {value.pdf_pages !== null && ` · ${value.pdf_pages} ${t.previewPages}`}
      {media &&
        ` · ${media.format.duration ?? '?'} ${t.seconds} · ${video?.codec_name ?? audio?.codec_name ?? ''} · ${media.format.bit_rate ?? '?'} bps`}
      {audio && ` · ${audio.sample_rate ?? '?'} Hz · ${audio.channels ?? '?'} ${t.audioChannels}`}
    </small>
  );
}
export default function PreviewPanel({ input, output }: { input?: string; output?: string }) {
  const before = usePreview(input),
    after = usePreview(output);
  const [slider, setSlider] = useState(50),
    [compare, setCompare] = useState(false);
  if (!input) return null;
  return (
    <section className="preview-panel">
      <div className="panel-heading">
        <span>{t.preview}</span>
        {before.value?.data_url && after.value?.data_url && (
          <button className="text-button" onClick={() => setCompare((v) => !v)}>
            {compare ? t.previewSide : t.previewSlider}
          </button>
        )}
      </div>
      <div className="preview-details">
        <strong>{t.before}</strong>
        {before.value && <Details value={before.value} />}
        {output && (
          <>
            <strong>{t.after}</strong>
            {after.value && <Details value={after.value} />}
            {before.value && after.value && (
              <small>
                {t.sizeDifference}: {pretty(after.value.info.bytes - before.value.info.bytes)} (
                {before.value.info.bytes
                  ? ((after.value.info.bytes / before.value.info.bytes - 1) * 100).toFixed(1)
                  : '?'}
                %)
              </small>
            )}
          </>
        )}
      </div>
      {compare && before.value?.data_url && after.value?.data_url ? (
        <>
          <div className="preview-comparison">
            <img src={before.value.data_url} alt={t.before} />
            <img
              src={after.value.data_url}
              alt={t.after}
              style={{ clipPath: `inset(0 ${100 - slider}% 0 0)` }}
            />
          </div>
          <input
            aria-label={t.previewSlider}
            type="range"
            min="0"
            max="100"
            value={slider}
            onChange={(e) => setSlider(Number(e.target.value))}
          />
        </>
      ) : (
        <div className="preview-images">
          {[before, ...(output ? [after] : [])].map(({ value, error }, i) => (
            <div key={i}>
              {value?.data_url ? (
                <img src={value.data_url} alt={i === 0 ? t.before : t.after} />
              ) : (
                <small>
                  {t.noPreview}: {localizeMessage(error || value?.reason) || t.working}
                </small>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
