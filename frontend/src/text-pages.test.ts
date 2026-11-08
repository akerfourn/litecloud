import { expect, it } from 'vitest';
import { textPage, TEXT_PAGE_CHARACTERS } from './text-pages';

it('keeps surrogate pairs intact at a large-text page boundary without losing characters', () => {
  const input = 'a'.repeat(TEXT_PAGE_CHARACTERS - 1) + '🙂tail';
  const first = textPage(input, 0);
  const second = textPage(input, 1);
  expect(first + second).toBe(input);
  expect(second.startsWith('🙂')).toBe(true);
  expect(first.length).toBeLessThanOrEqual(100000);
  expect(second.length).toBeLessThanOrEqual(100000);
});
