import { useEffect, useState, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { tr as t } from '../i18n';
import { pretty } from '../lib/format';
type Result = {
  width: number;
  height: number;
  sample_width: number;
  sample_height: number;
  baseline_png_bytes: number;
  candidates: {
    format: string;
    quality: number;
    lossless: boolean;
    bytes: number;
    milliseconds: number;
    global_ssim: number;
  }[];
};
export default function CompressionAnalysis({
  path,
  fail,
}: {
  path: string;
  fail: (e: unknown) => void;
}) {
  const [result, setResult] = useState<Result | null>(null),
    [busy, setBusy] = useState(false);
  const active = useRef<{ id: string; path: string } | null>(null);
  useEffect(() => {
    setResult(null);
    setBusy(false);
    return () => {
      const op = active.current;
      active.current = null;
      if (op) void invoke('cancel_operation', { id: op.id }).catch(() => {});
    };
  }, [path]);
  const run = async () => {
    const op = { id: crypto.randomUUID(), path };
    active.current = op;
    setBusy(true);
    try {
      const result = await invoke<Result>('compression_analysis', { path, operationId: op.id });
      if (active.current === op) setResult(result);
    } catch (e) {
      if (active.current === op && !String(e).includes('Cancelled')) fail(e);
    } finally {
      if (active.current === op) {
        setBusy(false);
        active.current = null;
      }
    }
  };
  return (
    <section className="settings-card">
      <h2>{t.analysisTitle}</h2>
      <p>{t.analysisHint}</p>
      <button className="button" disabled={busy} onClick={() => void run()}>
        {busy ? t.working : t.analysisRun}
      </button>
      {busy && (
        <button
          className="button"
          onClick={() => void invoke('cancel_operation', { id: active.current?.id }).catch(fail)}
        >
          {t.cancel}
        </button>
      )}
      {result && (
        <>
          <p>
            {result.sample_width} × {result.sample_height} · PNG {pretty(result.baseline_png_bytes)}
          </p>
          <table>
            <thead>
              <tr>
                <th>{t.target}</th>
                <th>{t.size}</th>
                <th>{t.analysisTime}</th>
                <th>Global SSIM (RGBA)</th>
              </tr>
            </thead>
            <tbody>
              {result.candidates.map((c, i) => (
                <tr key={i}>
                  <td>
                    {c.format.toUpperCase()} · {c.lossless ? t.lossless : `q${c.quality}`}
                  </td>
                  <td>{pretty(c.bytes)}</td>
                  <td>{c.milliseconds.toFixed(1)} ms</td>
                  <td>{c.global_ssim.toFixed(5)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </section>
  );
}
