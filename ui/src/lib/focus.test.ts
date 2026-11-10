import { expect, it } from 'vitest';
import { needsFocusReveal } from './focus';
it('reveals a partially clipped focused field while leaving visible controls in place', () => {
  expect(needsFocusReveal({ top: 912, bottom: 1032, left: 264, right: 837 }, 900, 1000)).toBe(true);
  expect(needsFocusReveal({ top: -2, bottom: 40, left: 20, right: 200 }, 900, 1000)).toBe(true);
  expect(needsFocusReveal({ top: 20, bottom: 60, left: 850, right: 910 }, 900, 1000)).toBe(true);
  expect(needsFocusReveal({ top: 20, bottom: 60, left: 20, right: 200 }, 900, 1000)).toBe(false);
});

import { focusBoundary } from './focus';
it('cycles desktop Tab focus at the document edges and leaves interior/menu navigation native', () => {
  expect(focusBoundary(4, 5, false)).toBe(0);
  expect(focusBoundary(0, 5, true)).toBe(4);
  expect(focusBoundary(2, 5, false)).toBe(null);
  expect(focusBoundary(-1, 5, false)).toBe(0);
  expect(focusBoundary(0, 0, false)).toBe(null);
});
