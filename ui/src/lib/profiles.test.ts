import { it, expect } from 'vitest';
import { profileAvailable, profileStem, type Profile } from './profiles';
import { defaults, type FileRow } from '../model';
it('profile filters and registry targets are both required', () => {
  const p: Profile = {
    name: 'Test',
    filters: ['png'],
    to: 'webp',
    options: defaults,
    output_dir: null,
    naming: '{stem}',
    conflict: 'rename',
    builtin: false,
  };
  const file = { path: 'x.png', info: { format: 'png' }, targets: ['webp'] } as FileRow;
  expect(profileAvailable(p, [file])).toBe(true);
  expect(profileAvailable(p, [{ ...file, targets: ['jpeg'] }])).toBe(false);
  expect(profileAvailable({ ...p, filters: ['jpeg'] }, [file])).toBe(false);
});

it('profile filenames remain distinct across batch rows', () => {
  const p = { naming: '{stem}-{format}', to: 'jpeg' } as Profile;
  expect(profileStem(p, 'C:/a.png')).toBe('a-jpg');
  expect(profileStem(p, 'C:/b.png')).toBe('b-jpg');
});

import { profileLabel } from './profiles';
import { setLanguage } from '../i18n';
it('translates built-in captions without changing profile identifiers or user names', () => {
  setLanguage('en');
  expect(profileLabel({ name: 'Fotoğraf Arşivleme', builtin: true })).toBe('Photo Archiving');
  expect(profileLabel({ name: 'Kendi profilim', builtin: false })).toBe('Kendi profilim');
  setLanguage('tr');
});

import { profileDraft } from './profiles';
it('editing preserves stored options, output and conflict while updating form fields', () => {
  const original = {
    name: 'Custom',
    filters: ['png'],
    to: 'webp',
    naming: '{stem}',
    builtin: false,
    options: { ...defaults, quality: 37 },
    output_dir: 'C:/exports',
    conflict: 'skip',
  } as Profile;
  const edited = profileDraft(
    original,
    { name: 'Custom', filters: ['jpeg'], to: 'png', naming: '{stem}-new' },
    { options: defaults, output_dir: null, conflict: 'rename' },
  );
  expect(edited.options.quality).toBe(37);
  expect(edited.output_dir).toBe('C:/exports');
  expect(edited.conflict).toBe('skip');
  expect(edited.to).toBe('png');
  expect(original.to).toBe('webp');
});
