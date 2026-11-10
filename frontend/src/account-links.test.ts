import { expect, it } from 'vitest';
import { accessToken } from './account-links';

it('reads only one well-formed token from a fragment', () => {
  const token = 'ab'.repeat(32);
  expect(accessToken(`#token=${token}`)).toBe(token);
  for (const fragment of [
    '',
    '#token=short',
    `#token=${token}&token=${token}`,
    `#token=${token}&flow=other`,
    `?token=${token}`,
  ]) {
    expect(accessToken(fragment)).toBeNull();
  }
});
