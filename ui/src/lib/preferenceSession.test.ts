import { expect, it } from 'vitest';
import { defaults } from '../model';
import type { Preferences } from './preferences';
import { settingsDirty } from './preferences';
import {
  applyImmediatePreferences,
  createPreferenceSession,
  initialAppearance,
} from './preferenceSession';
const base: Preferences = {
  language: 'en',
  theme: 'light',
  accent: '#b18cd6',
  startup: false,
  start_hidden: false,
  notifications: false,
  jobs: 2,
  cpu_percent: 100,
  memory_mib: 1024,
  temp_dir: null,
  hardware: false,
  codec: defaults,
  output_dir: null,
  keep_structure: false,
  conflict: 'rename',
  retention: { days: 90, max_terminal: 20000 },
};
it('uses backend appearance after load and sanitizes invalid pre-paint cache', () => {
  expect(initialAppearance({ theme: 'dark', accent: 'orange' }, base)).toEqual({
    theme: 'light',
    accent: '#b18cd6',
    jobs: 2,
  });
  expect(initialAppearance({ theme: 'dark', accent: 'orange' }).accent).toBe('#6750A4');
  expect(initialAppearance({ theme: 'light', accent: '#dc7458' }).accent).toBe('#dc7458');
});
it('persists immediate language and appearance through the narrow writer, keeping drafts separate', async () => {
  let persisted = structuredClone(base),
    snapshot = structuredClone(base),
    fullWrites = 0;
  const session = createPreferenceSession(
    {
      save: async (p) => {
        fullWrites++;
        persisted = structuredClone(p);
        return { preferences: persisted, warnings: [] };
      },
      update: async (patch) => {
        persisted = { ...persisted, ...patch };
        return { preferences: persisted, warnings: [] };
      },
    },
    (p) => {
      snapshot = p;
    },
  );
  await session.load(async () => base);
  const draft = { ...base, output_dir: 'C:/pending' };
  await Promise.all([
    session.update({ theme: 'dark' }),
    session.update({ accent: '#3F6EE8' }),
    session.update({ jobs: 3 }),
    session.update({ language: 'tr' }),
  ]);
  expect(fullWrites).toBe(0);
  expect(persisted).toMatchObject({
    theme: 'dark',
    accent: '#3F6EE8',
    jobs: 3,
    language: 'tr',
    output_dir: null,
  });
  expect(snapshot).toEqual(persisted);
  expect(
    settingsDirty({ ...base, theme: 'dark', accent: '#3F6EE8', jobs: 3, language: 'tr' }, base),
  ).toBe(false);
  expect(applyImmediatePreferences(draft, snapshot)).toMatchObject({
    language: 'tr',
    output_dir: 'C:/pending',
  });
  await session.save(draft);
  expect(fullWrites).toBe(1);
  expect(persisted).toMatchObject({
    theme: 'dark',
    accent: '#3F6EE8',
    jobs: 3,
    language: 'tr',
    output_dir: 'C:/pending',
  });
});
it('does not publish a failed narrow write, and accepts persisted values with follow-up warnings', async () => {
  let fail = true,
    accepted = base;
  const warnings: string[][] = [];
  const session = createPreferenceSession(
    {
      save: async (p) => ({ preferences: p, warnings: [] }),
      update: async (patch) => {
        if (fail) throw new Error('disk failure');
        return {
          preferences: { ...base, ...patch },
          warnings: ['Explorer menu update failed: denied'],
        };
      },
    },
    (p) => {
      accepted = p;
    },
    (w) => warnings.push(w),
  );
  await session.load(async () => base);
  await expect(session.update({ theme: 'dark' })).rejects.toThrow('disk failure');
  expect(accepted.theme).toBe('light');
  fail = false;
  await session.update({ language: 'tr' });
  expect(accepted.language).toBe('tr');
  expect(warnings.at(-1)).toEqual(['Explorer menu update failed: denied']);
});
it('serializes storage reload reads with writes so stale reads cannot overwrite an accepted snapshot', async () => {
  let persisted = structuredClone(base),
    accepted = base;
  let release!: () => void;
  const blocked = new Promise<void>((resolve) => {
    release = resolve;
  });
  const session = createPreferenceSession(
    {
      save: async (p) => ({ preferences: p, warnings: [] }),
      update: async (patch) => {
        await blocked;
        persisted = { ...persisted, ...patch };
        return { preferences: persisted, warnings: [] };
      },
    },
    (p) => {
      accepted = p;
    },
  );
  await session.load(async () => base);
  const write = session.update({ theme: 'dark' });
  let reads = 0;
  const reload = session.load(async () => {
    reads++;
    return structuredClone(persisted);
  });
  await Promise.resolve();
  expect(reads).toBe(0);
  release();
  await Promise.all([write, reload]);
  expect(accepted.theme).toBe('dark');
  expect(reads).toBe(1);
});

it('keeps unchanged drafts stable after Save so the Saved status is not cleared', () => {
  const draft = { ...base, output_dir: 'C:/pending' };
  expect(applyImmediatePreferences(draft, base)).toBe(draft);
  expect(applyImmediatePreferences(draft, { ...base, theme: 'dark' })).toEqual({
    ...draft,
    theme: 'dark',
  });
  expect(applyImmediatePreferences(null, base)).toBe(base);
});
