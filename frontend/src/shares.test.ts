import { describe, expect, it } from 'vitest';
import { localShareDate, sharePeriod, shareStatus, type ShareLink } from './shares';

describe('public share periods', () => {
  it('should keep each missing date independent and convert local input to server timestamps', () => {
    const date = '2030-04-12T18:30';
    const seconds = new Date(date).getTime() / 1000;
    expect(sharePeriod('', '')).toEqual({ starts_at: null, expires_at: null });
    expect(sharePeriod(date, '')).toEqual({ starts_at: seconds, expires_at: null });
    expect(sharePeriod('', date)).toEqual({ starts_at: null, expires_at: seconds });
    expect(localShareDate(seconds)).toBe(date);
    expect(localShareDate(null)).toBe('');
  });
  it('should reject impossible dates and reversed or zero-length periods', () => {
    expect(sharePeriod('2030-02-30T12:00', '')).toContain('valid local date and time');
    expect(sharePeriod('not-a-date', '')).toContain('valid local date and time');
    expect(sharePeriod('2030-04-12T18:30', '2030-04-12T18:30')).toContain('end after it starts');
    expect(sharePeriod('2030-04-12T18:30', '2030-04-11T18:30')).toContain('end after it starts');
  });
  it('should preserve precise API bounds when their date fields were not edited', () => {
    const base = new Date('2030-04-12T18:30').getTime() / 1000;
    const previous = { starts_at: base + 10, expires_at: base + 20 };
    expect(
      sharePeriod(
        localShareDate(previous.starts_at),
        localShareDate(previous.expires_at),
        previous,
      ),
    ).toEqual(previous);
  });
  it('should distinguish a scheduled link from an active or expired link', () => {
    for (const [status, label] of [
      ['suspended', 'Suspended'],
      ['active', 'Active'],
      ['scheduled', 'Scheduled'],
      ['expired', 'Expired'],
    ] as const)
      expect(shareStatus({ status } as ShareLink)).toBe(label);
  });
});
