import { describe, expect, it, vi } from 'vitest';
import { translations, setLanguage, tr } from './i18n';
describe('language coverage', () => {
  it('English covers every Turkish UI key', () => {
    const shape = (v: unknown): unknown =>
      Array.isArray(v)
        ? v.map(shape)
        : v && typeof v === 'object'
          ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shape(x)]))
          : typeof v;
    expect(shape(translations.en)).toEqual(shape(translations.tr));
  });
  it('switches actual rendered labels', () => {
    setLanguage('en');
    expect(tr.nav[6]).toBe('Settings');
    expect(tr.convert).toBe('Convert');
    setLanguage('tr');
    expect(tr.convert).toBe('Dönüştür');
  });
});

it('fresh profiles render English before preferences arrive', async () => {
  vi.resetModules();
  const fresh = await import('./i18n');
  expect(fresh.tr.nav[6]).toBe('Settings');
  fresh.setLanguage('tr');
  expect(fresh.tr.nav[6]).toBe('Ayarlar');
});
