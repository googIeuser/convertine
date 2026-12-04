import { describe, expect, it } from 'vitest';
import { canInstallEngine, downloadPercent, setupBanner, type SetupStatus } from './engines';

const idle: SetupStatus = {
  running: false,
  current: null,
  index: 0,
  count: 0,
  downloaded: 0,
  total: 0,
  installed: [],
  failed: [],
};
describe('automatic engine setup banner', () => {
  it('shows the current engine with its position and download percent', () => {
    expect(
      setupBanner({
        ...idle,
        running: true,
        current: 'libreoffice',
        index: 6,
        count: 6,
        downloaded: 94,
        total: 376,
      }),
    ).toEqual({ kind: 'running', name: 'LibreOffice', percent: 25, index: 6, count: 6 });
  });
  it('lists failures once the run ends and stays hidden otherwise', () => {
    expect(
      setupBanner({ ...idle, failed: [{ id: 'ffmpeg', error: 'offline' }], installed: ['pdfium'] }),
    ).toEqual({ kind: 'failed', names: ['FFmpeg'] });
    expect(setupBanner({ ...idle, installed: ['pdfium', 'pandoc'] })).toBeNull();
    expect(setupBanner({ ...idle, running: true })).toBeNull();
    expect(setupBanner(null)).toBeNull();
  });
});

describe('optional engine installation', () => {
  it('requires a missing supported engine and an idle installer', () => {
    expect(canInstallEngine({ installed: false, install_available: true }, false)).toBe(true);
    expect(canInstallEngine({ installed: true, install_available: true }, false)).toBe(false);
    expect(canInstallEngine({ installed: false, install_available: false }, false)).toBe(false);
    expect(canInstallEngine({ installed: false, install_available: true }, true)).toBe(false);
  });
  it('uses received bytes for bounded progress', () => {
    expect(downloadPercent(5, 10)).toBe(50);
    expect(downloadPercent(30, 10)).toBe(100);
    expect(downloadPercent(1, 0)).toBe(0);
  });
});
