import { expect, it, vi } from 'vitest';
async function load(injected: unknown) {
  vi.resetModules();
  vi.stubGlobal('window', injected);
  try {
    return await import('./displayPaths');
  } finally {
    vi.unstubAllGlobals();
  }
}
it('uses injected roots on the very first display call without an IPC refresh', async () => {
  const module = await load({
    __CONVERTINE_DISPLAY_ROOTS__: [{ name: 'USERPROFILE', path: String.raw`C:\Users\Alice` }],
  });
  expect(module.displayText(String.raw`C:\Users\Alice\a.png`)).toBe(
    String.raw`%USERPROFILE%\a.png`,
  );
});
it('never blanks text when roots are missing, malformed or unavailable', async () => {
  const failing = Object.defineProperty({}, '__CONVERTINE_DISPLAY_ROOTS__', {
    get() {
      throw new Error('roots unavailable');
    },
  });
  for (const injected of [
    {},
    { __CONVERTINE_DISPLAY_ROOTS__: null },
    { __CONVERTINE_DISPLAY_ROOTS__: 'invalid' },
    failing,
  ]) {
    const module = await load(injected);
    for (const text of ['see https://example.com/help', String.raw`failed C:\Users\Alice\a.png`])
      expect(module.displayText(text)).toBe(text);
  }
});
