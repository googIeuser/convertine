import { describe, expect, it } from 'vitest';
import { commonTargets, defaultOutput, move, type FileRow } from './model';
describe('registry-driven targets', () => {
  it('hides incompatible targets', () => {
    expect(
      commonTargets([
        { targets: ['png', 'pdf'], info: { format: 'png' }, error: null },
        { targets: ['pdf', 'jxl'], info: { format: 'jpeg' }, error: null },
      ] as FileRow[]),
    ).toEqual(['pdf']);
  });
  it('does not invent capabilities', () => {
    expect(commonTargets([])).toEqual([]);
  });
  it('preserves PDF order on moves', () => {
    expect(move(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b']);
    expect(move(['a'], 0, -1)).toEqual(['a']);
  });
  it('keeps Unicode output paths', () => {
    expect(defaultOutput('C:\\çalışma\\文件.png')).toBe('C:\\çalışma\\Convertine Output');
  });
});

import { queueViewForPage } from './model';
it('keeps completed status visible in the quick panel', () => {
  expect(queueViewForPage(2, true)).toBe('all');
  expect(queueViewForPage(2, false)).toBe('active');
  expect(queueViewForPage(3, false)).toBe('history');
});
