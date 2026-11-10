import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { expect, it } from 'vitest';
const script = readFileSync(new URL('../../public/theme-bootstrap.js', import.meta.url), 'utf8');
function boot(
  cache: Record<string, string>,
  saved: { theme: string; accent: string },
  type = 'navigate',
) {
  const values = new Map(Object.entries(cache)),
    vars: Record<string, string> = {};
  const root = {
    dataset: {} as Record<string, string>,
    style: {
      colorScheme: '',
      setProperty: (key: string, value: string) => {
        vars[key] = value;
      },
    },
  };
  runInNewContext(script, {
    window: { __CONVERTINE_APPEARANCE__: saved },
    document: { documentElement: root },
    localStorage: {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
    },
    performance: { getEntriesByType: () => [{ type }] },
  });
  return { root, vars, values };
}
it('first load paints the saved light scheme even without a WebView cache', () => {
  const result = boot({}, { theme: 'light', accent: '#1F8A70' });
  expect(result.root.dataset.theme).toBe('light');
  expect(result.vars['--surface']).toBe('#fdf7ff');
  expect(result.values.get('accent')).toBe('#1F8A70');
});
it('reload uses the last persisted cache instead of a stale window creation snapshot', () => {
  const result = boot(
    { theme: 'dark', accent: '#3F6EE8' },
    { theme: 'light', accent: '#6750A4' },
    'reload',
  );
  expect(result.root.dataset.theme).toBe('dark');
  expect(result.values.get('accent')).toBe('#3F6EE8');
});
it('poisoned cache falls back to injected saved settings and valid fallback roles', () => {
  const result = boot(
    {
      theme: 'garbage',
      accent: 'orange',
      'material-scheme': JSON.stringify({ theme: 'light', seed: '#6750A4', vars: null }),
    },
    { theme: 'light', accent: '#6750A4' },
  );
  expect(result.root.dataset.theme).toBe('light');
  expect(result.values.get('accent')).toBe('#6750A4');
  expect(result.vars['--surface']).toBe('#fdf7ff');
});
