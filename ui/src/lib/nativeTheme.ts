import { invoke, isTauri } from '@tauri-apps/api/core';
export function captionAppearance(seed: string, theme: string, roles: Record<string, string>) {
  return {
    theme: theme === 'light' ? 'light' : 'dark',
    seed,
    caption: roles['--surface'],
    text: roles['--on-surface'],
    border: roles['--outline-variant'],
  };
}
let pending = Promise.resolve();
export function syncNativeTheme(seed: string, theme: string, roles: Record<string, string>) {
  if (!isTauri()) return;
  // Preserve order when theme/accent changes arrive close together.
  const scheme = captionAppearance(seed, theme, roles);
  pending = pending
    .then(() => invoke<void>('window_appearance', scheme))
    .catch((error: unknown) => {
      console.warn('Native window appearance unavailable', error);
    });
}
