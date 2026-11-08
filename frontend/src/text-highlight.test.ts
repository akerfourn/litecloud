import { expect, it } from 'vitest';
import { common, createLowlight } from 'lowlight';
import { safeTokens, type HighlightToken } from './text-highlight';

function text(tokens: HighlightToken[]): string {
  return tokens.map((token) => token.text ?? text(token.children)).join('');
}

it('preserves script-looking text while exposing only safe token data', () => {
  const input = '<script src="https://example.test/steal">window.executed=true</script>';
  const tokens = safeTokens(createLowlight(common).highlight('xml', input).children);
  expect(text(tokens)).toBe(input);
  expect(JSON.stringify(tokens)).not.toContain('tagName');
  expect(tokens.some((token) => token.children.length > 0)).toBe(true);
});

it('drops element attributes instead of forwarding potentially executable markup', () => {
  const tokens = safeTokens([
    {
      type: 'element',
      tagName: 'script',
      properties: {
        src: 'https://example.test',
        onload: 'run()',
        className: ['hljs-string', '" onclick="run()'],
      },
      children: [{ type: 'text', value: '<img onerror=run()>' }],
    },
  ]);
  expect(tokens).toEqual([
    {
      text: null,
      classes: 'hljs-string',
      children: [{ text: '<img onerror=run()>', classes: '', children: [] }],
    },
  ]);
});
