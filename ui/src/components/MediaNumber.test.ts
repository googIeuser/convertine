import { expect, it } from 'vitest';
import { parseMediaNumber } from './MediaSettings';

it('never produces null for required media fields or fractions for integer fields', () => {
  // Required u8/u32 fields (crf, audio bitrate): clearing keeps the last value.
  expect(parseMediaNumber('', true, false)).toBeUndefined();
  expect(parseMediaNumber('   ', true, false)).toBeUndefined();
  // Optional fields clear to null (automatic).
  expect(parseMediaNumber('', true, true)).toBeNull();
  // Integer backend fields never receive decimals.
  expect(parseMediaNumber('23.6', true, false)).toBe(24);
  expect(parseMediaNumber('1920.2', true, true)).toBe(1920);
  // f64 fields keep fractions.
  expect(parseMediaNumber('0.5', false, false)).toBe(0.5);
  expect(parseMediaNumber('-', true, true)).toBeUndefined();
  expect(parseMediaNumber('1e400', false, true)).toBeUndefined();
});
