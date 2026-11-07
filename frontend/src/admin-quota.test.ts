import { describe, expect, it } from 'vitest';
import { quotaBytes } from './admin-quota';

describe('admin quota input', () => {
  it('converts GiB into bytes and rounds fractional bytes', () => {
    expect(quotaBytes('750')).toBe(805306368000);
    expect(quotaBytes('0.5')).toBe(536870912);
    expect(quotaBytes('0.1')).toBe(107374182);
  });
  it('rejects non-positive, non-finite and unsafe byte values', () => {
    for (const value of ['', '0', '-1', 'no', 'Infinity', '0.0000000001', '8388608'])
      expect(quotaBytes(value)).toBeNull();
  });
});
