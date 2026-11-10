import { expect, it } from 'vitest';
import { argbFromHex, lstarFromArgb } from '@material/material-color-utilities';
import { colorRoles } from './theme';
import { captionAppearance } from './nativeTheme';
function contrast(a: string, b: string) {
  const luminance = (hex: string) => {
    const l = lstarFromArgb(argbFromHex(hex));
    return l > 8 ? ((l + 16) / 116) ** 3 : l / 903.296;
  };
  const x = luminance(a),
    y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
it('generates accessible light and dark schemes from new and legacy seeds', () => {
  for (const seed of [
    '#6750A4',
    '#3F6EE8',
    '#1F8A70',
    '#C4572E',
    '#B3427A',
    '#dc7458',
    '#b18cd6',
  ]) {
    for (const dark of [false, true]) {
      const roles = colorRoles(seed, dark);
      expect(roles['--primary']).toMatch(/^#[0-9a-f]{6}$/i);
      for (const [text, background] of [
        ['on-surface', 'surface'],
        ['on-surface-variant', 'surface-container'],
        ['on-primary', 'primary'],
        ['on-secondary-container', 'secondary-container'],
        ['on-error-container', 'error-container'],
      ]) {
        expect(contrast(roles['--' + text], roles['--' + background])).toBeGreaterThanOrEqual(4.5);
      }
    }
  }
  expect(colorRoles('#6750A4', false)).not.toEqual(colorRoles('#1F8A70', false));
  expect(colorRoles('invalid', false)).toEqual(colorRoles('#6750A4', false));
});

it('uses the adjoining shell surface and readable text for native captions in every scheme', () => {
  for (const dark of [false, true])
    for (const seed of ['#6750A4', '#1F8A70']) {
      const roles = colorRoles(seed, dark);
      expect(captionAppearance(seed, dark ? 'dark' : 'light', roles)).toEqual({
        theme: dark ? 'dark' : 'light',
        seed,
        caption: roles['--surface'],
        text: roles['--on-surface'],
        border: roles['--outline-variant'],
      });
    }
});
