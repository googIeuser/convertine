import type { Options, Request } from '../model';
export type Preferences = {
  language: 'tr' | 'en';
  theme: 'dark' | 'light';
  accent: string;
  startup: boolean;
  start_hidden: boolean;
  notifications: boolean;
  auto_update?: boolean;
  jobs: number;
  cpu_percent: number;
  memory_mib: number;
  temp_dir: string | null;
  hardware: boolean;
  codec: Options;
  output_dir: string | null;
  keep_structure: boolean;
  conflict: Request['conflict'];
  retention: { days: number; max_terminal: number };
};
export function structuredOutput(root: string, input: string, output: string) {
  const normalize = (s: string) => s.replaceAll('\\', '/').replace(/\/$/, '');
  const base = normalize(root);
  const path = normalize(input);
  if (!base || !path.toLowerCase().startsWith(base.toLowerCase() + '/')) return output;
  const relative = path
    .slice(base.length + 1)
    .split('/')
    .slice(0, -1)
    .join('/');
  if (relative.split('/').some((p) => p === '..' || p === '.'))
    throw new Error('Unsafe relative folder');
  return relative ? normalize(output) + '/' + relative : output;
}

export function settingsDirty(current: unknown, saved: unknown): boolean {
  if (current == null || saved == null) return false;
  const canonical = (value: unknown): unknown => {
    if (Array.isArray(value)) return value.map(canonical);
    if (value && typeof value === 'object')
      return Object.fromEntries(
        Object.entries(value)
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([k, v]) => [k, canonical(v)]),
      );
    return value;
  };
  const draft = (value: unknown) =>
    Object.fromEntries(
      Object.entries(value as object).filter(
        ([key]) => !['theme', 'accent', 'jobs', 'language'].includes(key),
      ),
    );
  return JSON.stringify(canonical(draft(current))) !== JSON.stringify(canonical(draft(saved)));
}
