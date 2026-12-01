import {
  defaults,
  type Options,
  type FileRow,
  type Format,
  type Job,
  type Request,
} from '../model';
import { isMedia } from './media';
export type UsageStat = { source: Format; target: Format; count: number; last_used: number };
export type RecentJob = { job: Job; source: Format | null; finished_at: number };
export type HomeData = {
  usage: UsageStat[];
  last: RecentJob | null;
  engines: Record<string, boolean>;
};
export type HomeFlow = { id: string; sources: Format[]; target: Format; engine?: string };
const videos: Format[] = ['mov', 'mkv', 'avi', 'webm', 'wmv', 'flv', 'mpeg', 'ts', 'gif'];
export const homeFlows: HomeFlow[] = [
  { id: 'png-jpeg', sources: ['png'], target: 'jpeg' },
  { id: 'jpeg-png', sources: ['jpeg'], target: 'png' },
  { id: 'webp-jpeg', sources: ['webp'], target: 'jpeg' },
  { id: 'images-pdf', sources: ['png', 'jpeg', 'webp', 'tiff', 'jxl'], target: 'pdf' },
  { id: 'pdf-png', sources: ['pdf'], target: 'png', engine: 'pdfium' },
  { id: 'video-mp4', sources: videos, target: 'mp4', engine: 'ffmpeg' },
  {
    id: 'media-mp3',
    sources: [...videos, 'mp4', 'wav', 'flac', 'aac', 'm4a', 'alac', 'ogg', 'opus', 'aiff', 'wma'],
    target: 'mp3',
    engine: 'ffmpeg',
  },
  { id: 'docx-pdf', sources: ['docx'], target: 'pdf', engine: 'libreoffice' },
];
export function rankUsage(
  rows: UsageStat[],
  now = Math.floor(Date.now() / 1000),
  limit = 4,
): UsageStat[] {
  const score = (r: UsageStat) =>
    r.count * Math.pow(2, -Math.max(0, now - r.last_used) / (30 * 86400));
  return rows
    .filter((r) => Number.isFinite(r.count) && r.count > 0 && Number.isFinite(r.last_used))
    .slice()
    .sort(
      (a, b) =>
        score(b) - score(a) ||
        b.last_used - a.last_used ||
        (a.source + '-' + a.target).localeCompare(b.source + '-' + b.target),
    )
    .slice(0, limit);
}
export function canReuseFiles(files: FileRow[], sources: Format[], target: Format) {
  return (
    files.length > 0 &&
    files.every((f) => f.info && sources.includes(f.info.format) && f.targets.includes(target))
  );
}
export const formatLabel = (f: string) =>
  f === 'jpeg' ? 'JPG' : f === 'sevenz' ? '7z' : f === 'frames' ? 'PNG' : f.toUpperCase();
export function relativeTime(at: number, now: number, language: string) {
  const seconds = Math.max(0, now - at);
  const unit: Intl.RelativeTimeFormatUnit =
    seconds < 60 ? 'second' : seconds < 3600 ? 'minute' : seconds < 86400 ? 'hour' : 'day';
  const size = unit === 'second' ? 1 : unit === 'minute' ? 60 : unit === 'hour' ? 3600 : 86400;
  return new Intl.RelativeTimeFormat(language, { numeric: 'auto' }).format(
    -Math.floor(seconds / size),
    unit,
  );
}
export function extensions(sources: Format[]) {
  const aliases: Partial<Record<Format, string[]>> = {
    jpeg: ['jpg', 'jpeg'],
    raw: ['raw', 'dng', 'cr2', 'cr3', 'nef', 'nrw', 'arw', 'raf', 'orf', 'rw2', 'pef', 'srw'],
    heic: ['heic', 'heif'],
    tiff: ['tif', 'tiff'],
    sevenz: ['7z'],
    markdown: ['md', 'markdown'],
    html: ['html', 'htm'],
    alac: ['m4a', 'alac'],
    tgz: ['tgz', 'tar.gz'],
    txz: ['txz', 'tar.xz'],
  };
  return [...new Set(sources.flatMap((f) => aliases[f] ?? [f]))];
}
export function homePicker(sources: Format[]): {
  directory: boolean;
  multiple: boolean;
  filters?: { name: string; extensions: string[] }[];
} {
  if (sources.length === 1 && sources[0] === 'folder') return { directory: true, multiple: false };
  return {
    directory: false,
    multiple: true,
    filters: [{ name: sources.map(formatLabel).join(' / '), extensions: extensions(sources) }],
  };
}

export function requiredEngine(source: Format, target: Format) {
  if (source === 'dwg') return 'libredwg';
  if (source === 'heic') return 'heic';
  if (source === 'pdf' && target !== 'pdf') return 'pdfium';
  if (isMedia(source) || isMedia(target)) return 'ffmpeg';
  if (source === 'docx' && target === 'pdf') return 'libreoffice';
  if (['docx', 'doc', 'odt', 'rtf', 'pptx'].includes(source)) return 'libreoffice';
  return undefined;
}

export function repeatDraft(request: Request) {
  return {
    target: request.to,
    options: structuredClone(request.options),
    output: request.output_dir,
    conflict: request.conflict,
    merge: request.to === 'pdf' && request.inputs.length > 1,
    batchRoot: '',
  };
}

export function homeFlowOptions(reuse: boolean, current: Options, saved?: Options): Options {
  return structuredClone(reuse ? current : (saved ?? defaults));
}
