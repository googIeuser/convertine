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
