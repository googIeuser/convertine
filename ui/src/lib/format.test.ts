import { it, expect } from 'vitest';
import { pretty } from './format';
import { setLanguage } from '../i18n';
it('formats signed sizes with the selected UI locale and absolute magnitude', () => {
  setLanguage('en');
  expect(pretty(1536)).toBe('1.5 KB');
  expect(pretty(-2 * 1048576)).toBe('-2 MB');
  setLanguage('tr');
  expect(pretty(1536)).toBe('1,5 KB');
});
