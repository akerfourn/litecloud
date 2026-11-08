import { expect, it } from 'vitest';
import { parsePreviewLimit } from './admin-preview-settings';

it('accepts zero, fractional MiB and the configured boundary', () => {
  expect(parsePreviewLimit('0', 100)).toBe(0);
  expect(parsePreviewLimit('0.5', 4)).toBe(524288);
  expect(parsePreviewLimit('100', 100)).toBe(104857600);
});

it('rejects missing, non-finite, negative and excessive limits', () => {
  for (const value of ['', ' ', 'Infinity', '-1', 'abc', '4.01']) {
    expect(() => parsePreviewLimit(value, 4)).toThrow('Saisissez une taille entre 0 et 4 Mio.');
  }
});
