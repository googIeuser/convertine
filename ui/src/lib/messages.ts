import { displayText } from './displayPaths';
import { currentLanguage } from '../i18n';
import translations from './message-translations.json';
const escape = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const lossless = 'Lossless conversion does not always make a file smaller.';
const fixedLosslessTail = new Set([
  'Output parsed and verified. {notice} {}',
  'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. Links/special files skipped: {}. {}',
  'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. {}',
]);
const patterns = Object.entries(translations)
  .filter(([en, tr]) => en !== tr)
  .sort(([a], [b]) => b.length - a.length)
  .map(([en, tr]) => {
    const parts = en.split(/\{[^}]*\}/g);
    const body = parts
      .map(
        (part, i) =>
          escape(part) +
          (i === parts.length - 1
            ? ''
            : fixedLosslessTail.has(en) && i === parts.length - 2
              ? '(' + escape(lossless) + ')'
              : '(.*?)'),
      )
      .join('');
    const exact =
      en === '{:?}; streams/duration/codec verified. {} {} {}'
        ? new RegExp(
            '^(.+?); streams/duration/codec verified\\. (.*?) (' +
              escape('Lossy-to-lossless conversion does not recover lost information.') +
              '|) (' +
              escape(lossless) +
              ')$',
            's',
          )
        : null;
    return { en, tr, pattern: new RegExp('^' + body + '$', 's'), exact };
  });
const nestedMessages = new Set([
  'Output parsed and verified. {notice} {}',
  'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. Links/special files skipped: {}. {}',
  'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. {}',
  'skip: {reason}',
  'skip: unsupported format: {reason}',
  'busy/readiness failure {}: {e}; {}',
  'Unsupported conversion: {0}',
  'Invalid or corrupt input: {0}',
  'Input exceeds resource limit: {0}',
  'Input/output error: {0}',
  'Database error: {0}',
  'Verification failed: {0}',
  'Invalid option: {0}',
  '{:?}; streams/duration/codec verified. {} {} {}',
  '{} TIFF: ICC can be preserved; EXIF and XMP are not preserved. {LOSSLESS_NOTICE}',
]);
export function localizeMessage(message: string | null | undefined): string {
  if (!message) return '';
  if (currentLanguage() !== 'tr') return displayText(message);
  const translate = (value: string, depth: number): string => {
    if (depth > 8) return value;
    // Only known developer-authored composite segments recurse; captured filenames stay opaque.
    const warning =
      /^(Explorer menu update failed|History cleanup failed|Tray language update failed|Concurrency update failed): ([\s\S]*)$/.exec(
        value,
      );
    if (warning) return translate(warning[1], depth + 1) + ': ' + translate(warning[2], depth + 1);
    // A full diagnostic wins over any shorter segment. Captured names/paths stay opaque.
    for (const { en, tr, pattern, exact } of patterns) {
      const match = exact?.exec(value) ?? pattern.exec(value);
      if (!match) continue;
      let i = 0;
      return tr.replace(/\{[^}]*\}/g, (token) => {
        const argument = match[++i] ?? token;
        return nestedMessages.has(en) ? translate(argument, depth + 1) : argument;
      });
    }
    // File-prefixed diagnostics keep the entire drive/UNC path, including spaces and colons.
    if (/^(?:[a-z]:[\\/]|\\\\)/i.test(value)) {
      const separator = value.indexOf(': ');
      if (separator >= 0)
        return value.slice(0, separator + 2) + translate(value.slice(separator + 2), depth + 1);
    }
    return value;
  };
  return displayText(translate(message, 0));
}
