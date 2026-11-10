import { expect, it } from 'vitest';
import { structuredOutput, settingsDirty } from './preferences';
it('keeps nested folders without escaping the output', () => {
  expect(structuredOutput('C:/in', 'C:/in/çalışma/文件.png', 'D:/out')).toBe('D:/out/çalışma');
  expect(structuredOutput('C:/in', 'C:/other/a.png', 'D:/out')).toBe('D:/out');
  expect(() => structuredOutput('C:/in', 'C:/in/../a.png', 'D:/out')).toThrow();
});

it('tracks edits, reversions and successful-save snapshots, including nested settings', () => {
  const saved = { language: 'en', theme: 'dark', accent: '#6750A4', jobs: 2, codec: { effort: 7 } };
  expect(settingsDirty(saved, saved)).toBe(false);
  for (const edit of [{ codec: { effort: 8 } }]) {
    const current = { ...saved, ...edit };
    expect(settingsDirty(current, saved)).toBe(true);
    expect(settingsDirty(current, structuredClone(current))).toBe(false);
  }
  const reverted = { ...saved, jobs: 3 };
  reverted.jobs = 2;
  expect(settingsDirty(reverted, saved)).toBe(false);
  expect(settingsDirty(null, saved)).toBe(false);
  expect(settingsDirty(saved, null)).toBe(false);
  expect(settingsDirty({ jobs: 2, language: 'en' }, { language: 'en', jobs: 2 })).toBe(false);
});

it('excludes immediately persisted language from the Save draft', () => {
  expect(
    settingsDirty(
      { language: 'tr', codec: { effort: 7 } },
      { language: 'en', codec: { effort: 7 } },
    ),
  ).toBe(false);
});
