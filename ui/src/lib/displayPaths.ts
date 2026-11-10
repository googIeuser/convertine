export type DisplayRoot = { name: string; path: string };
const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** Presentation only: never pass this result back to a filesystem command. */
export function shortenPaths(text: string, roots: readonly DisplayRoot[]): string {
  const sorted = roots
    .map(({ name, path }) => ({
      name,
      path: path
        .replace(/^\\\\\?\\UNC\\/i, '\\\\')
        .replace(/^\\\\\?\\/, '')
        .replace(/[\\/]+$/, ''),
    }))
    .filter(
      ({ name, path }) =>
        /^[A-Za-z][A-Za-z0-9_()]*$/.test(name) && /^(?:[a-z]:[\\/]|\\\\)/i.test(path),
    )
    .sort((a, b) => b.path.length - a.path.length);
  let result = text;
  for (const { name, path } of sorted) {
    const root = path
      .split(/[\\/]+/)
      .map(escape)
      .join(String.raw`[\\/]+`);
    const extended = path.startsWith('\\\\')
      ? String.raw`(?:[\\/]+\?[\\/]+UNC)?`
      : String.raw`(?:[\\/]+\?[\\/]+)?`;
    // Keep file URLs / attached -o arguments intact; do not enter HTTP URL paths.
    const before = String.raw`(?<![A-Za-z0-9\\/])((?:file:///|-o)?)`;
    const after = '(?=$|[\\\\/"\'`<>|*?,;\\)\\]\\}\\r\\n]|\\.(?=\\s|$))';
    const pattern = new RegExp(before + extended + root + after, 'giu');
    result = result.replace(
      pattern,
      (match: string, prefix: string, offset: number, source: string) => {
        // A forward-slash UNC spelling can also be a URL authority; keep the URL intact.
        if (
          path.startsWith('\\') &&
          match.startsWith('//') &&
          /[a-z][a-z0-9+.-]*:$/i.test(source.slice(0, offset))
        )
          return match;
        return prefix + '%' + name + '%';
      },
    );
  }
  return result;
}
function injectedRoots(): readonly DisplayRoot[] {
  try {
    const value: unknown =
      typeof window === 'undefined' ? [] : Reflect.get(window, '__CONVERTINE_DISPLAY_ROOTS__');
    if (!Array.isArray(value)) return [];
    return value
      .filter(
        (root: unknown): root is DisplayRoot =>
          !!root &&
          typeof root === 'object' &&
          typeof Reflect.get(root, 'name') === 'string' &&
          typeof Reflect.get(root, 'path') === 'string',
      )
      .map(({ name, path }) => ({ name, path }));
  } catch {
    return [];
  }
}
// Installed synchronously by Rust before any document/module code executes.
const runtimeRoots = injectedRoots();
export function displayText(text: string): string {
  return shortenPaths(text, runtimeRoots);
}
