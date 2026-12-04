export type EngineId =
  'ffmpeg' | 'ffprobe' | 'pdfium' | 'libreoffice' | 'pandoc' | 'libredwg' | 'heic';
export type EngineReport = {
  id: EngineId;
  name: string;
  path: string | null;
  version: string | null;
  installed: boolean;
  cached: boolean;
  probe_error: string | null;
  license: string;
  formats: string[];
  disk_bytes: number;
  official_url: string;
  install_available: boolean;
  install_reason: string;
};
export type EnginePin = {
  id: EngineId;
  version: string;
  url: string;
  sha256: string;
  bytes: number;
  license: string;
  license_url: string;
};
export function canInstallEngine(
  engine: Pick<EngineReport, 'installed' | 'install_available'>,
  busy: boolean,
) {
  return !busy && !engine.installed && engine.install_available;
}
export function downloadPercent(received: number, total: number) {
  return total > 0 ? Math.min(100, Math.max(0, Math.floor((received / total) * 100))) : 0;
}
export const ENGINE_NAMES: Record<EngineId, string> = {
  ffmpeg: 'FFmpeg',
  ffprobe: 'FFprobe',
  pdfium: 'PDFium',
  libreoffice: 'LibreOffice',
  pandoc: 'Pandoc',
  libredwg: 'LibreDWG',
  heic: 'HEIC',
};
/** Background engine setup started by the app at launch (`engine-setup` event). */
export type SetupStatus = {
  running: boolean;
  current: EngineId | null;
  index: number;
  count: number;
  downloaded: number;
  total: number;
  installed: EngineId[];
  failed: { id: EngineId; error: string }[];
};
export type SetupBanner =
  | { kind: 'running'; name: string; percent: number; index: number; count: number }
  | { kind: 'failed'; names: string[] }
  | null;
export function setupBanner(status: SetupStatus | null): SetupBanner {
  if (!status) return null;
  if (status.running && status.current)
    return {
      kind: 'running',
      name: ENGINE_NAMES[status.current],
      percent: downloadPercent(status.downloaded, status.total),
      index: status.index,
      count: status.count,
    };
  if (!status.running && status.failed.length)
    return { kind: 'failed', names: status.failed.map((f) => ENGINE_NAMES[f.id]) };
  return null;
}
