import { syncNativeTheme } from './nativeTheme';
import { argbFromHex, Hct, hexFromArgb, SchemeTonalSpot } from '@material/material-color-utilities';
export const defaultSeed = '#6750A4';
export const seeds = ['#6750A4', '#3F6EE8', '#1F8A70', '#C4572E', '#B3427A'];
const roles = [
  'primary',
  'onPrimary',
  'primaryContainer',
  'onPrimaryContainer',
  'secondary',
  'onSecondary',
  'secondaryContainer',
  'onSecondaryContainer',
  'tertiary',
  'onTertiary',
  'tertiaryContainer',
  'onTertiaryContainer',
  'error',
  'onError',
  'errorContainer',
  'onErrorContainer',
  'surface',
  'surfaceDim',
  'surfaceBright',
  'surfaceContainerLowest',
  'surfaceContainerLow',
  'surfaceContainer',
  'surfaceContainerHigh',
  'surfaceContainerHighest',
  'onSurface',
  'onSurfaceVariant',
  'outline',
  'outlineVariant',
  'inverseSurface',
  'inverseOnSurface',
  'inversePrimary',
  'scrim',
  'shadow',
] as const;
export function colorRoles(seed: string, dark: boolean): Record<string, string> {
  const valid = /^#[0-9a-f]{6}$/i.test(seed) ? seed : defaultSeed;
  const scheme = new SchemeTonalSpot(Hct.fromInt(argbFromHex(valid)), dark, 0);
  return Object.fromEntries(
    roles.map((role) => [
      '--' + role.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase()),
      hexFromArgb(scheme[role]),
    ]),
  );
}
export function applyTheme(seed: string, theme: string) {
  const dark = theme !== 'light';
  const vars = colorRoles(seed, dark);
  for (const [key, value] of Object.entries(vars))
    document.documentElement.style.setProperty(key, value);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document.documentElement.style.colorScheme = dark ? 'dark' : 'light';
  syncNativeTheme(/^#[0-9a-f]{6}$/i.test(seed) ? seed : defaultSeed, dark ? 'dark' : 'light', vars);
  try {
    localStorage.setItem('material-scheme', JSON.stringify({ seed, theme, vars }));
  } catch {
    /* Storage may be unavailable. */
  }
}
// Synchronous module execution precedes React and the first rendered frame.
if (typeof document !== 'undefined')
  applyTheme(
    localStorage.getItem('accent') ?? defaultSeed,
    localStorage.getItem('theme') ?? 'dark',
  );
