import { expect, it } from 'vitest';
import { rankUsage, canReuseFiles, formatLabel, relativeTime } from './home';
import { type FileRow } from '../model';
it('ranks recent counts deterministically and ignores invalid usage', () => {
  const now = 1800000000;
  const rows = [
    { source: 'png', target: 'jpeg', count: 10, last_used: now - 120 * 86400 },
    { source: 'webp', target: 'png', count: 2, last_used: now },
    { source: 'jpeg', target: 'png', count: 1, last_used: now },
    { source: 'csv', target: 'xlsx', count: 0, last_used: now },
  ];
  expect(rankUsage(rows as never, now).map((r) => r.source)).toEqual(['webp', 'jpeg', 'png']);
  expect(rankUsage([...rows].reverse() as never, now)).toEqual(rankUsage(rows as never, now));
  expect(formatLabel('jpeg')).toBe('JPG');
  expect(formatLabel('sevenz')).toBe('7z');
});
it('uses already selected files only when every source and target matches', () => {
  const file = {
    path: 'a.png',
    info: { format: 'png' },
    targets: ['jpeg'],
    error: null,
  } as FileRow;
  expect(canReuseFiles([file], ['png'], 'jpeg')).toBe(true);
  expect(canReuseFiles([], ['png'], 'jpeg')).toBe(false);
  expect(canReuseFiles([file, { ...file, info: null }], ['png'], 'jpeg')).toBe(false);
  expect(canReuseFiles([file], ['webp'], 'jpeg')).toBe(false);
  expect(canReuseFiles([file], ['png'], 'pdf')).toBe(false);
});
it('formats relative completion times in the selected language', () => {
  expect(relativeTime(100, 220, 'en')).toContain('2 minutes');
  expect(relativeTime(100, 220, 'tr')).toContain('2 dakika');
});

import { repeatDraft } from './home';
import { defaults, type Request } from '../model';
it('repeating restores exact settings without reapplying a previous batch folder', () => {
  const request: Request = {
    inputs: ['C:/batch/sub/a.png'],
    to: 'webp',
    options: { ...defaults, quality: 34 },
    output_dir: 'C:/out/sub',
    conflict: 'skip',
  };
  const draft = repeatDraft(request);
  expect(draft.output).toBe('C:/out/sub');
  expect(draft.options.quality).toBe(34);
  expect(draft.conflict).toBe('skip');
  expect(draft.target).toBe('webp');
  expect(draft.batchRoot).toBe('');
});

import { homeFlowOptions } from './home';
it('a matching Home selection keeps current options; a new selection uses saved defaults', () => {
  const current = { ...defaults, quality: 34 };
  const saved = { ...defaults, quality: 46 };
  expect(homeFlowOptions(true, current, saved).quality).toBe(34);
  expect(homeFlowOptions(false, current, saved).quality).toBe(46);
  expect(homeFlowOptions(false, current).quality).toBe(defaults.quality);
});

import { homePicker, extensions } from './home';
it('uses a folder picker for archive habits and includes real source extension aliases', () => {
  expect(homePicker(['folder'])).toEqual({ directory: true, multiple: false });
  expect(homePicker(['jpeg']).filters?.[0].extensions).toEqual(['jpg', 'jpeg']);
  expect(extensions(['markdown', 'html', 'alac'])).toEqual([
    'md',
    'markdown',
    'html',
    'htm',
    'm4a',
    'alac',
  ]);
});

import { commonTargets } from '../model';
it('unsupported inspection rows do not block valid batch targets', () => {
  const good = {
    path: 'a.png',
    info: { format: 'png' },
    error: null,
    targets: ['webp', 'jpeg'],
  } as FileRow;
  const bad = { path: 'unsupported.bin', info: null, error: 'unsupported', targets: [] } as FileRow;
  expect(commonTargets([bad, good])).toEqual(['webp', 'jpeg']);
});
