import { mediaDefaults, type MediaOptions, type MediaInfo } from './lib/media';
export const DEFAULT_OUTPUT_DIR = 'Convertine Output';
export type Format =
  | 'dwg'
  | 'dxf'
  | 'raw'
  | 'psd'
  | 'heic'
  | 'avif'
  | 'bmp'
  | 'tga'
  | 'docx'
  | 'doc'
  | 'odt'
  | 'rtf'
  | 'pptx'
  | 'markdown'
  | 'html'
  | 'csv'
  | 'tsv'
  | 'json'
  | 'yaml'
  | 'toml'
  | 'xml'
  | 'xlsx'
  | 'zip'
  | 'sevenz'
  | 'tar'
  | 'tgz'
  | 'txz'
  | 'gz'
  | 'extract'
  | 'folder'
  | 'tiff'
  | 'txt'
  | 'png'
  | 'jpeg'
  | 'webp'
  | 'jxl'
  | 'pdf'
  | 'mp4'
  | 'mov'
  | 'mkv'
  | 'avi'
  | 'webm'
  | 'wmv'
  | 'flv'
  | 'mpeg'
  | 'ts'
  | 'gif'
  | 'mp3'
  | 'wav'
  | 'flac'
  | 'aac'
  | 'm4a'
  | 'alac'
  | 'ogg'
  | 'opus'
  | 'aiff'
  | 'wma'
  | 'frames';

export function isCad(format?: Format) {
  return format === 'dwg' || format === 'dxf';
}
export function canMergePhotos(files: FileRow[]) {
  return (
    files.length > 0 &&
    files.every((file) => ['png', 'jpeg', 'tiff'].includes(file.info?.format ?? ''))
  );
}

export function isSpecialtyPhoto(source: Format | undefined, target: Format) {
  return (
    !!source &&
    (['raw', 'psd', 'heic', 'avif', 'bmp', 'tga'].includes(source) ||
      ['avif', 'bmp'].includes(target))
  );
}
export type PdfOptions = {
  page_text?: string;
  action: 'merge' | 'split' | 'select' | 'rotate' | null;
  pages: number[];
  degrees: number;
};
export type DataOptions = { nested: 'reject' | 'flatten' | 'json_cells'; sheet: string | null };
export type Options = {
  output_stem?: string | null;
  metadata?: 'keep' | 'strip';
  data?: DataOptions;
  pdf?: PdfOptions;
  media?: MediaOptions;
  lossless: boolean;
  quality: number;
  effort: number;
  jxl_mode: 'reconstruction' | 'pixel_lossless' | 'lossy';
  dpi: number;
};
export type FileInfo = {
  media?: MediaInfo | null;
  path: string;
  format: Format;
  extension_mismatch: boolean;
  bytes: number;
  width: number;
  height: number;
};
export type FileRow = {
  recommendations?: { target: Format; purpose: string; reason: string }[];
  path: string;
  info: FileInfo | null;
  targets: Format[];
  error: string | null;
};
export type Request = {
  inputs: string[];
  to: Format;
  output_dir: string;
  options: Options;
  conflict: 'skip' | 'overwrite' | 'rename';
};
export type Conversion = {
  output: string;
  input_bytes: number;
  output_bytes: number;
  skipped: boolean;
  lossless: boolean;
  message: string;
};
export type Job = {
  id: number;
  state: string;
  request: Request;
  result: Conversion | null;
  error: string | null;
  progress: number;
};
export type JobSummary = {
  id: number;
  state: string;
  first_input: string;
  input_count: number;
  to: Format;
  progress: number;
  output: string | null;
  input_bytes: number | null;
  output_bytes: number | null;
  skipped: boolean;
  message: string | null;
  error: string | null;
};
export type QueueView = 'all' | 'active' | 'history';
export type JobPage = {
  rows: JobSummary[];
  counts: Record<string, number>;
  total: number;
  offset: number;
};
export function commonTargets(files: FileRow[]): Format[] {
  const valid = files.filter((f) => !f.error && f.info && f.targets.length);
  return valid.length
    ? valid[0].targets.filter((t) => valid.every((f) => f.targets.includes(t)))
    : [];
}
export function name(path: string) {
  return path.split(/[\\/]/).at(-1) ?? path;
}
export function defaultOutput(path: string) {
  return path.replace(/[\\/][^\\/]*$/, '') + '\\' + DEFAULT_OUTPUT_DIR;
}
export function move<T>(items: T[], from: number, to: number) {
  const next = [...items];
  if (to < 0 || to >= items.length) return next;
  const [v] = next.splice(from, 1);
  next.splice(to, 0, v);
  return next;
}
export const defaults: Options = {
  media: mediaDefaults,
  lossless: false,
  quality: 85,
  effort: 7,
  jxl_mode: 'reconstruction',
  dpi: 96,
};

export function queueViewForPage(page: number, quick = false): QueueView {
  return quick ? 'all' : page === 2 ? 'active' : page === 3 ? 'history' : 'all';
}
