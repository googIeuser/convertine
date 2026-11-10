import Dropdown from './Dropdown';
import { tr as t } from '../i18n';
import type { DataOptions, Format } from '../model';
export const dataDefaults: DataOptions = { nested: 'reject', sheet: null };
export default function DataSettings({
  source,
  target,
  value,
  set,
}: {
  source: Format;
  target: Format;
  value: DataOptions;
  set: (v: DataOptions) => void;
}) {
  return (
    <>
      {source === 'json' && target === 'csv' && (
        <>
          <label>{t.nestedJson}</label>
          <Dropdown
            label={t.nestedJson}
            value={value.nested}
            onChange={(v) => set({ ...value, nested: v as DataOptions['nested'] })}
            items={[
              { value: 'reject', label: t.nestedReject },
              { value: 'flatten', label: t.nestedFlatten },
              { value: 'json_cells', label: t.nestedCells },
            ]}
          />
          <small>{t.csvLoss}</small>
        </>
      )}
      {source === 'xlsx' && (
        <>
          <label>{t.sheet}</label>
          <input
            aria-label={t.sheet}
            value={value.sheet ?? ''}
            onChange={(e) => set({ ...value, sheet: e.target.value || null })}
          />
          <small>{t.sheetLoss}</small>
        </>
      )}
    </>
  );
}
