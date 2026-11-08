import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

test('test_media_csp_should_allow_only_the_pinned_component_styles', () => {
  const policy = readFileSync(
    new URL('../server/src/security-policy.txt', import.meta.url),
    'utf8',
  );
  for (const name of ['poster', 'thumbnail']) {
    const file = new URL(
      `../node_modules/@videojs/html/dist/default/ui/${name}/element.js`,
      import.meta.url,
    );
    const source = readFileSync(file, 'utf8');
    const match = /const SHADOW_CSS = `\\\r?\n([\s\S]*?)`;/.exec(source);
    assert(match !== null, `${name}: review the component styles after upgrading Video.js`);
    const css = match[1].replace(/\r\n/g, '\n');
    assert(!css.includes('${') && !css.includes('\\'), `${name}: expected literal CSS`);
    const hash = createHash('sha256').update(css).digest('base64');
    assert(
      policy.includes(`'sha256-${hash}'`),
      `${name}: the CSP must permit this exact stylesheet`,
    );
  }
  assert(
    !policy.includes("'unsafe-inline'"),
    'arbitrary inline scripts and styles must stay blocked',
  );
  assert(policy.includes("media-src 'self'"), 'media must stay on the authenticated origin');
});
