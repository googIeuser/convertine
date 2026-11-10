import Dropdown from './Dropdown';
import { tr as t } from '../i18n';
import type { PdfOptions } from '../model';
export const pdfDefaults: PdfOptions = { action: null, pages: [], degrees: 90 };
export default function PdfSettings({
  value,
  set,
  tools,
}: {
  value: PdfOptions;
  set: (v: PdfOptions) => void;
  tools: boolean;
}) {
  const pages = value.page_text ?? value.pages.join(',');
  const parsed = parsePdfPages(pages);
  function change(text: string) {
    const parsed = parsePdfPages(text);
    set({ ...value, page_text: text, pages: parsed ?? [] });
  }
  return (
    <div className="advanced-content">
      {tools && (
        <>
          <label>{t.pdfTool}</label>
          <Dropdown
            label={t.pdfTool}
            value={value.action ?? 'merge'}
            onChange={(v) => set({ ...value, action: v as PdfOptions['action'] })}
            items={[
              { value: 'merge', label: t.pdfMergeTool },
              { value: 'split', label: t.pdfSplitTool },
              { value: 'select', label: t.pdfSelectTool },
              { value: 'rotate', label: t.pdfRotateTool },
            ]}
          />
        </>
      )}
      <label>{t.pdfPages}</label>
      <input aria-label={t.pdfPages} value={pages} onChange={(e) => change(e.target.value)} />
      {!parsed && <small role="alert">{t.pdfPages}</small>}
      {tools && value.action === 'rotate' && (
        <>
          <label>{t.pdfDegrees}</label>
          <Dropdown
            label={t.pdfDegrees}
            value={String(value.degrees)}
            onChange={(v) => set({ ...value, degrees: Number(v) })}
            items={[90, 180, 270].map((v) => ({ value: String(v), label: `${v}°` }))}
          />
        </>
      )}
      <small>{t.pdfToolNotice}</small>
    </div>
  );
}

export function parsePdfPages(text: string): number[] | null {
  if (!text.trim()) return [];
  const out: number[] = [];
  for (const part of text.split(',')) {
    const match = /^\s*(\d+)(?:\s*-\s*(\d+))?\s*$/.exec(part);
    if (!match) return null;
    const a = Number(match[1]),
      b = Number(match[2] ?? a);
    if (a < 1 || b < a || b > 10000 || out.length + b - a + 1 > 10000) return null;
    for (let n = a; n <= b; n++) out.push(n);
  }
  return out;
}
