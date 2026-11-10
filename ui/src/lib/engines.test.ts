import { describe, expect, it } from 'vitest';
import { canInstallEngine, downloadPercent } from './engines';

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
