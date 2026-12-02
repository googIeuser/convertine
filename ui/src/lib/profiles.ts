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

// Source formats a profile can filter on (backend Format, lowercase serde names).
const SOURCE_FORMATS: readonly Format[] = [
  'png',
  'jpeg',
  'webp',
  'jxl',
  'tiff',
  'gif',
  'bmp',
  'tga',
  'psd',
  'raw',
  'heic',
  'avif',
  'pdf',
  'docx',
  'doc',
  'odt',
  'rtf',
  'pptx',
  'xlsx',
  'markdown',
  'html',
  'txt',
  'csv',
  'tsv',
  'json',
  'yaml',
  'toml',
  'xml',
  'zip',
  'sevenz',
  'tar',
  'tgz',
  'txz',
  'gz',
  'folder',
  'mp4',
  'mov',
  'mkv',
  'avi',
  'webm',
  'wmv',
  'flv',
  'mpeg',
  'ts',
  'mp3',
  'wav',
  'flac',
  'aac',
  'm4a',
  'alac',
  'ogg',
  'opus',
  'aiff',
  'wma',
  'dwg',
  'dxf',
];
// Everyday extensions people type for the canonical format names.
const FORMAT_ALIASES: Partial<Record<string, Format>> = {
  jpg: 'jpeg',
  jpe: 'jpeg',
  jfif: 'jpeg',
  tif: 'tiff',
  yml: 'yaml',
  md: 'markdown',
  htm: 'html',
  '7z': 'sevenz',
  seven_z: 'sevenz',
  'tar.gz': 'tgz',
  'tar.xz': 'txz',
  gzip: 'gz',
  heif: 'heic',
  mpg: 'mpeg',
  aif: 'aiff',
};
/** Normalizes free-text profile filters ("JPG, .png") without a backend round trip. */
export function parseFilters(text: string): { formats: Format[]; unknown: string[] } {
  const formats: Format[] = [];
  const unknown: string[] = [];
  for (const token of text.split(/[,;\s]+/)) {
    const name = token.trim().toLowerCase().replace(/^\.+/, '');
    if (!name) continue;
    const format = Object.hasOwn(FORMAT_ALIASES, name)
      ? FORMAT_ALIASES[name]
      : SOURCE_FORMATS.find((format) => format === name);
    if (!format) unknown.push(token);
    else if (!formats.includes(format)) formats.push(format);
  }
  return { formats, unknown };
}

export function profileStem(p: Pick<Profile, 'naming' | 'to'>, path: string) {
  // Compound archive extensions are removed whole, matching the backend output names.
  const name = path.replace(/^.*[\\/]/, '');
  const compound = /\.tar\.(gz|xz|bz2|zst|lz|lzma|z)$/i;
  const stem = compound.test(name) ? name.replace(compound, '') : name.replace(/\.[^.]+$/, '');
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
