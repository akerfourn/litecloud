import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:http';
import { dirname, extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

// Isolated UI fixture: no personal browser profile, real account, or LiteCloud data is used.
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'frontend', 'dist');
const cache = join(root, '.cache');
const output = join(cache, 'ui-check');
mkdirSync(output, { recursive: true });
assert(existsSync(join(dist, 'index.html')), 'Build the frontend first: npm run build:web');
const candidates = [
  process.env.LITECLOUD_CHROME,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
];
const chrome = candidates.find((candidate) => candidate !== undefined && existsSync(candidate));
assert(
  chrome !== undefined,
  'Chrome is required for this optional check. Set LITECLOUD_CHROME to its executable path.',
);
const profile = mkdtempSync(join(cache, 'ui-browser-'));
const modified = 1791230400;
const text =
  'Mon petit cloud\n\nUn espace pour les souvenirs et les projets.\n<script>window.fixtureExecuted=true</script>\n';
const entries = [
  ['Documents', true, 0],
  ['Photos de famille', true, 0],
  ['Petits projets', true, 0],
  ['Notes du jour.txt', false, Buffer.byteLength(text)],
  ['Au bord du lac.jpg', false, 2480412],
  ['Un dimanche ensemble.mp4', false, 18428000],
  ['Les bonnes recettes.pdf', false, 328000],
].map(([name, directory, size], index) => ({
  id: index + 1,
  name,
  path: name,
  is_directory: directory,
  size,
  modified,
  etag: `fixture-${index}`,
}));
let loggedIn = true;
const csp =
  "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob:; connect-src 'self'; font-src 'self'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'; object-src 'none'";
const server = createServer(async (request, response) => {
  response.setHeader('Content-Security-Policy', csp);
  response.setHeader('X-Content-Type-Options', 'nosniff');
  const url = new URL(request.url, 'http://127.0.0.1');
  function json(data, status = 200) {
    response.writeHead(status, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(data));
  }
  if (url.pathname === '/api/v1/auth/me') {
    json({ id: 'fixture', username: 'camille', quota: 10737418240 }, loggedIn ? 200 : 401);
    return;
  }
  if (url.pathname === '/api/v1/quota') {
    json({ used: 1628543210, quota: 10737418240 });
    return;
  }
  if (url.pathname === '/api/v1/files') {
    const parent = url.searchParams.get('path') ?? '';
    json(entries.filter((entry) => entry.path.split('/').slice(0, -1).join('/') === parent));
    return;
  }
  if (url.pathname === '/api/v1/trash' || url.pathname === '/api/v1/auth/tokens') {
    json([]);
    return;
  }
  if (url.pathname === '/api/v1/directories' && request.method === 'POST') {
    let body = '';
    for await (const chunk of request) body += chunk;
    const { path } = JSON.parse(body);
    entries.push({
      id: 100,
      name: path.split('/').at(-1),
      path,
      is_directory: true,
      size: 0,
      modified,
      etag: 'new-fixture',
    });
    response.writeHead(201);
    response.end();
    return;
  }
  if (url.pathname === '/api/v1/content') {
    response.writeHead(200, { 'Content-Type': 'application/octet-stream', etag: '"fixture-3"' });
    response.end(text);
    return;
  }
  try {
    let path = resolve(dist, `.${decodeURIComponent(url.pathname)}`);
    if (url.pathname === '/') path = join(dist, 'index.html');
    if (!path.startsWith(dist + sep)) {
      response.writeHead(404);
      response.end();
      return;
    }
    const mime =
      {
        '.html': 'text/html',
        '.js': 'application/javascript',
        '.css': 'text/css',
        '.svg': 'image/svg+xml',
      }[extname(path)] ?? 'application/octet-stream';
    const contents = readFileSync(path);
    response.writeHead(200, { 'Content-Type': mime });
    response.end(contents);
  } catch {
    response.writeHead(404);
    response.end();
  }
});
server.listen(0, '127.0.0.1');
await once(server, 'listening');
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = spawn(
  chrome,
  [
    '--headless',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-sync',
    '--disable-extensions',
    '--remote-debugging-port=0',
    `--user-data-dir=${profile}`,
    'about:blank',
  ],
  { windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] },
);
let stderr = '';
browser.stderr.on('data', (chunk) => {
  stderr = (stderr + chunk).slice(-16000);
});
browser.stdout.resume();
let socket;
let sequence = 0;
const pending = new Map();
const exceptions = [];
async function until(check, label) {
  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    const value = await check();
    if (value) return value;
    await new Promise((done) => setTimeout(done, 50));
  }
  throw new Error(`Timed out: ${label}`);
}
function command(method, params = {}) {
  const id = ++sequence;
  return new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`CDP timeout: ${method}`));
    }, 10000);
    pending.set(id, { resolve, reject, timeout });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const result = await command('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (result.exceptionDetails !== undefined)
    throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
  return result.result.value;
}
async function ready(expression) {
  return until(() => evaluate(expression), expression);
}
async function screenshot(name) {
  const metrics = await command('Page.getLayoutMetrics');
  const { data } = await command('Page.captureScreenshot', {
    captureBeyondViewport: true,
    clip: {
      x: 0,
      y: 0,
      width: metrics.cssLayoutViewport.clientWidth,
      height: metrics.cssContentSize.height,
      scale: 1,
    },
  });
  writeFileSync(join(output, name), Buffer.from(data, 'base64'));
}
try {
  const endpoint = await until(
    () => stderr.match(/DevTools listening on (ws:\/\/[^\s]+)/)?.[1],
    'isolated Chrome startup',
  );
  const debug = new URL(endpoint);
  const pages = await (await fetch(`http://${debug.host}/json/list`)).json();
  const page = pages.find((page) => page.type === 'page');
  assert(page?.webSocketDebuggerUrl !== undefined, 'Expected one isolated test page');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Runtime.exceptionThrown')
      exceptions.push(message.params.exceptionDetails.text);
    const request = pending.get(message.id);
    if (request === undefined) return;
    clearTimeout(request.timeout);
    pending.delete(message.id);
    if (message.error !== undefined) request.reject(new Error(JSON.stringify(message.error)));
    else request.resolve(message.result);
  });
  await command('Page.enable');
  await command('Runtime.enable');
  await command('Emulation.setEmulatedMedia', {
    features: [
      { name: 'prefers-reduced-motion', value: 'reduce' },
      { name: 'prefers-color-scheme', value: 'light' },
    ],
  });
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await command('Page.navigate', { url: origin });
  await ready("document.querySelectorAll('tbody tr').length === 7");
  await ready("document.querySelector('.storage-meter progress') !== null");
  await screenshot('files-list.png');
  await evaluate("document.querySelector('.breadcrumbs button').click()");
  assert.equal(
    await evaluate("document.querySelectorAll('tbody tr').length"),
    7,
    'Opening the current breadcrumb must keep the folder contents',
  );
  await evaluate('document.querySelector(\'[aria-label="Vue grille"]\').click()');
  await ready("document.querySelectorAll('.file-card').length === 7");
  await screenshot('files-grid.png');
  await evaluate("document.querySelector('.file-actions summary').click()");
  await ready("document.querySelector('.file-actions[open] .action-menu') !== null");
  assert.equal(
    await evaluate("document.querySelector('.action-menu').getBoundingClientRect().width > 150"),
    true,
  );
  await evaluate("document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))");
  await ready("document.querySelector('.file-actions[open]') === null");
  await evaluate(
    "Array.from(document.querySelectorAll('.file-card-open')).find(button => button.title === 'Notes du jour.txt').click()",
  );
  await ready("document.querySelector('.preview-text') !== null");
  assert.equal(
    await evaluate('window.fixtureExecuted === undefined'),
    true,
    'Preview text must never execute markup',
  );
  await screenshot('text-preview.png');
  await evaluate("document.querySelector('.preview-header button').click()");
  await ready("document.querySelector('.preview-dialog') === null");
  await evaluate(
    "Array.from(document.querySelectorAll('.page-heading button')).find(button => button.textContent.includes('Nouveau dossier')).click()",
  );
  await ready("document.querySelector('dialog[open] input') !== null");
  await evaluate(
    "document.querySelector('dialog input').value = 'Un projet de plus'; document.querySelector('dialog form').requestSubmit()",
  );
  await ready(
    "document.querySelector('dialog[open]') === null && document.querySelectorAll('.file-card').length === 8",
  );
  await evaluate('document.querySelector(\'[aria-label="Passer en mode sombre"]\').click()');
  await ready("document.documentElement.dataset.theme === 'dark'");
  await screenshot('files-dark.png');
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Sécurité')).click()",
  );
  await ready("document.querySelector('.settings-grid') !== null");
  await screenshot('security.png');
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Corbeille')).click()",
  );
  await ready("document.querySelector('.empty-state h2') !== null");
  await screenshot('trash.png');
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mes fichiers')).click()",
  );
  await ready("document.querySelectorAll('.file-card').length === 8");
  await evaluate('document.querySelector(\'[aria-label="Passer en mode clair"]\').click()');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  await evaluate("document.querySelector('.file-actions summary').click()");
  assert.equal(
    await evaluate(
      "(() => { const menu = document.querySelector('.action-menu').getBoundingClientRect(); return menu.left >= 0 && menu.right <= innerWidth; })()",
    ),
    true,
    'Mobile action menu must stay within the viewport',
  );
  await evaluate("document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))");
  await screenshot('files-mobile.png');
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Mobile page must not overflow horizontally',
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Sécurité')).click()",
  );
  await ready("document.querySelector('.settings-grid') !== null");
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Mobile settings must not overflow horizontally',
  );
  await screenshot('security-mobile.png');
  loggedIn = false;
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await command('Page.reload');
  await ready("document.querySelector('.login-form') !== null");
  await screenshot('login.png');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Mobile login must not overflow horizontally',
  );
  await screenshot('login-mobile.png');
  assert.deepEqual(exceptions, [], 'No unhandled JavaScript exception during UI checks');
  console.log(`UI checks passed. Fictional-data screenshots: ${output}`);
} catch (error) {
  writeFileSync(join(output, 'browser.log'), stderr);
  throw error;
} finally {
  if (socket?.readyState === WebSocket.OPEN) {
    void command('Browser.close').catch(() => undefined);
  }
  if (browser.exitCode === null && browser.signalCode === null)
    await Promise.race([once(browser, 'exit'), new Promise((done) => setTimeout(done, 3000))]);
  if (browser.exitCode === null && browser.signalCode === null) {
    browser.kill();
    await once(browser, 'exit');
  }
  for (const item of pending.values()) {
    clearTimeout(item.timeout);
    item.resolve({});
  }
  socket?.close();
  server.closeAllConnections();
  server.close();
  const resolved = realpathSync(profile);
  assert(
    resolved.startsWith(realpathSync(cache) + sep),
    'Test profile must remain inside the workspace cache',
  );
  rmSync(resolved, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}
