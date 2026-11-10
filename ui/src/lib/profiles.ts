import { tr as t } from '../i18n';
import type { Format, Options, Request, FileRow } from '../model';
export type Profile = {
  name: string;
  filters: Format[];
  to: Format;
  options: Options;
  output_dir: string | null;
  naming: string;
  conflict: Request['conflict'];
  builtin: boolean;
};
export function profileAvailable(p: Profile, files: FileRow[]) {
  return (
    files.length > 0 &&
    files.every((f) => !!f.info && p.filters.includes(f.info.format) && f.targets.includes(p.to))
  );
}

export function profileStem(p: Pick<Profile, 'naming' | 'to'>, path: string) {
  const stem = path.replace(/^.*[\\/]/, '').replace(/\.[^.]+$/, '');
  const extension: Partial<Record<Format, string>> = {
    jpeg: 'jpg',
    sevenz: '7z',
    alac: 'm4a',
    markdown: 'md',
    tgz: 'tar.gz',
    txz: 'tar.xz',
  };
  return p.naming.replaceAll('{stem}', stem).replaceAll('{format}', extension[p.to] ?? p.to);
}

export function profileLabel(p: Pick<Profile, 'name' | 'builtin'>) {
  return p.builtin ? (t.builtinProfiles[p.name] ?? p.name) : p.name;
}

export function profileDraft(
  original: Profile | null,
  fields: Pick<Profile, 'name' | 'filters' | 'to' | 'naming'>,
  current: Pick<Profile, 'options' | 'output_dir' | 'conflict'>,
): Profile {
  return { ...(original ?? current), ...fields, builtin: false };
}
