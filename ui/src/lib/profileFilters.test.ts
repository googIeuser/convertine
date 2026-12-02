import { expect, it } from 'vitest';
import { parseFilters, profileStem } from './profiles';

it('normalizes typed profile filters and reports unknown names instead of sending them', () => {
  expect(parseFilters('PNG, .jpg; tif yml md 7z tar.gz')).toEqual({
    formats: ['png', 'jpeg', 'tiff', 'yaml', 'markdown', 'sevenz', 'tgz'],
    unknown: [],
  });
  // Half-typed input while the user is still typing "jpeg".
  expect(parseFilters('png, j')).toEqual({ formats: ['png'], unknown: ['j'] });
  expect(parseFilters('folder, gzip, __proto__, constructor')).toEqual({
    formats: ['folder', 'gz'],
    unknown: ['__proto__', 'constructor'],
  });
  expect(parseFilters('png,png,PNG')).toEqual({ formats: ['png'], unknown: [] });
  expect(parseFilters(' , ')).toEqual({ formats: [], unknown: [] });
});

it('profile stems drop compound archive extensions whole like the backend', () => {
  const p = { naming: '{stem}', to: 'zip' as const };
  expect(profileStem(p, 'C:\\in\\photos.tar.gz')).toBe('photos');
  expect(profileStem(p, '/in/report.v2.png')).toBe('report.v2');
  expect(profileStem(p, 'backup.TAR.XZ')).toBe('backup');
});
