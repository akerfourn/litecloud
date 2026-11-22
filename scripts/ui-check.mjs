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
const development = process.argv.includes('--dev');
mkdirSync(output, { recursive: true });
if (!development)
  assert(existsSync(join(dist, 'index.html')), 'Build the frontend first: npm run build:web');
const nonce = 'litecloud-ui-fixture';
let vite = null;
if (development) {
  const { createServer: createViteServer } = await import('vite');
  const { default: preact } = await import('@preact/preset-vite');
  const { pdfAssets } = await import('../frontend/pdf-assets.mjs');
  vite = await createViteServer({
    root: join(root, 'frontend'),
    configFile: false,
    plugins: [preact({ prefreshEnabled: false }), ...pdfAssets()],
    html: { cspNonce: nonce },
    server: { middlewareMode: true, hmr: false },
    logLevel: 'error',
  });
}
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
function fixturePdf() {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>',
  ];
  for (let index = 0; index < 3; index++)
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Resources << /Font << /F1 6 0 R >> >> /Contents ${index + 7} 0 R >>`,
    );
  objects.push('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>');
  for (let index = 0; index < 3; index++) {
    const content = `BT /F1 18 Tf 30 440 Td (LiteCloud PDF - page ${index + 1}) Tj ET`;
    objects.push(`<< /Length ${content.length} >>\nstream\n${content}\nendstream`);
  }
  const padding = 'x'.repeat(1500000);
  objects.push(`<< /Length ${padding.length} >>\nstream\n${padding}\nendstream`);
  let result = '%PDF-1.7\n';
  const offsets = [0];
  for (let index = 0; index < objects.length; index++) {
    offsets.push(Buffer.byteLength(result));
    result += `${index + 1} 0 obj\n${objects[index]}\nendobj\n`;
  }
  const xref = Buffer.byteLength(result);
  result += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets.slice(1)) result += `${String(offset).padStart(10, '0')} 00000 n \n`;
  result += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(result);
}
const pdfBytes = fixturePdf();
const pdfRequests = [];
const codeText =
  'export function greeting(name: string): string {\n  return `<script>${name}</script>`;\n}\n';
const imageBytes = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aX2cAAAAASUVORK5CYII=',
  'base64',
);
const imageRequests = [];
const galleryFixtures = new Map();
const galleryRequests = [];
const videoBytes = readFileSync(join(root, 'scripts', 'fixtures', 'preview.mp4'));
function fixtureAudio() {
  const samples = 20 * 8000;
  const wav = Buffer.alloc(44 + samples, 128);
  wav.write('RIFF', 0);
  wav.writeUInt32LE(36 + samples, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(8000, 24);
  wav.writeUInt32LE(8000, 28);
  wav.writeUInt16LE(1, 32);
  wav.writeUInt16LE(8, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(samples, 40);
  return wav;
}
const audioBytes = fixtureAudio();
const mediaRequests = [];
const deletions = [];
const trashEntries = [];
const trashMutations = [];
const publicShares = new Map();
const sharePasswords = new Map();
const publicShareGrants = new Map();
const publicShareReads = [];
let publicShareSequence = 500;
let trashListRequests = 0;
let quotaRequests = 0;
let holdTrashMutation = false;
let pendingTrashMutation = null;
let activeTrashMutations = 0;
let maximumTrashMutations = 0;
const previewSettings = { image_auto_bytes: 0, pdf_auto_bytes: 1048576, text_auto_bytes: 1048576 };
const entries = [
  ['Documents', true, 0],
  ['Photos de famille', true, 0],
  ['Petits projets', true, 0],
  ['Notes du jour.txt', false, Buffer.byteLength(text)],
  ['Au bord du lac.jpg', false, 2480412],
  ['Un dimanche ensemble.mp4', false, 18428000],
  ['Les bonnes recettes.pdf', false, pdfBytes.length],
].map(([name, directory, size], index) => ({
  id: index + 1,
  name,
  path: name,
  is_directory: directory,
  size,
  size_status: 'ready',
  modified,
  etag: `fixture-${index}`,
}));
entries.push(
  {
    id: 20,
    name: 'Archives',
    path: 'Documents/Archives',
    is_directory: true,
    size: 0,
    size_status: 'ready',
    modified,
    etag: 'fixture-archives',
  },
  {
    id: 21,
    name: 'Été',
    path: 'Photos de famille/Été',
    is_directory: true,
    size: 0,
    size_status: 'ready',
    modified,
    etag: 'fixture-summer',
  },
  {
    id: 22,
    name: 'Notes du jour.txt',
    path: 'Photos de famille/Notes du jour.txt',
    is_directory: false,
    size: 3,
    modified,
    etag: 'fixture-conflict',
  },
);
const folderRequests = [];
let holdFileList = false;
let pendingFileList = null;
const sizeRequests = [];
let finishFolderSizes = false;
entries.find((entry) => entry.path === 'Documents').size = 328107;
entries.find((entry) => entry.path === 'Photos de famille').size_status = 'pending';
entries.find((entry) => entry.path === 'Petits projets').size = 2048;
entries.find((entry) => entry.path === 'Petits projets').size_status = 'stale';
const transfers = [];
const uploads = [];
const chunkUploads = new Map();
const chunkRequests = [];
let loggedIn = true;
let preferredLanguage = null;
let defaultLanguage = 'en';
let mfaEnabled = false;
const assetRequests = [];
const adminUpdates = [];
const accountLinks = new Map();
const linkConfirmations = new Set();
const linkAcceptances = [];
const requestPaths = [];
let accountLinkSequence = 0;
const usageRequests = [];
let failUsage = false;
let adminListRequests = 0;
const accountUsage = {
  camille: {
    used: 1628543210,
    files: 1073741824,
    trash: 536870912,
    transfers: 17930474,
    size_status: 'ready',
  },
  alex: {
    used: 429496729600,
    files: 343597383680,
    trash: 85899345920,
    transfers: 0,
    size_status: 'ready',
  },
  robin: { used: 0, files: 0, trash: 0, transfers: 0, size_status: 'ready' },
};
const accounts = [
  {
    username: 'camille',
    quota: 10737418240,
    enabled: true,
    is_admin: true,
    two_factor_enabled: true,
  },
  {
    username: 'alex',
    quota: 536870912000,
    enabled: true,
    is_admin: false,
    two_factor_enabled: false,
  },
  {
    username: 'robin',
    quota: 53687091200,
    enabled: false,
    is_admin: false,
    two_factor_enabled: true,
  },
];
function sessionUser() {
  return {
    id: 'fixture',
    username: 'camille',
    quota: 10737418240,
    is_admin: true,
    two_factor_enabled: mfaEnabled,
    can_admin: mfaEnabled,
    preferred_language: preferredLanguage,
  };
}
const csp = readFileSync(join(root, 'server', 'src', 'security-policy.txt'), 'utf8').trim();
const server = createServer(async (request, response) => {
  let policy = csp;
  if (development)
    policy = csp.replace("style-src 'self'", `style-src 'self' 'nonce-${nonce}' 'report-sample'`);
  response.setHeader('Content-Security-Policy', policy);
  response.setHeader('X-Content-Type-Options', 'nosniff');
  const url = new URL(request.url, 'http://127.0.0.1');
  requestPaths.push(url.pathname + url.search);
  if (url.pathname.startsWith('/assets/') || (development && url.pathname.startsWith('/src/')))
    assetRequests.push(url.pathname);
  function json(data, status = 200) {
    response.writeHead(status, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(data));
  }
  if (url.pathname === '/api/v1/shares') {
    if (!loggedIn) {
      json({ error: 'Connexion requise.' }, 401);
      return;
    }
    if (request.method === 'GET') {
      const path = url.searchParams.get('path');
      json(
        [...publicShares.values()]
          .filter((share) => path === null || share.path === path)
          .map(shareView),
      );
      return;
    }
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const input = JSON.parse(raw);
    const file = entries.find((entry) => entry.path === input.path);
    assert.equal(request.headers['if-match'], `"${file.etag}"`);
    const share = fixtureShare(input.path, input.password ?? '', input.starts_at, input.expires_at);
    json(shareView(share), 201);
    return;
  }
  const publicShareId = /^\/api\/v1\/shares\/(\d+)$/.exec(url.pathname)?.[1];
  if (publicShareId !== undefined) {
    const id = Number(publicShareId);
    const share = publicShares.get(id);
    assert(share !== undefined);
    for (const [grant, linkId] of publicShareGrants)
      if (linkId === id) publicShareGrants.delete(grant);
    if (request.method === 'DELETE') {
      publicShares.delete(id);
      refreshSharedBadge(share.path);
      response.writeHead(204);
      response.end();
      return;
    }
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const input = JSON.parse(raw);
    share.starts_at = input.starts_at;
    share.expires_at = input.expires_at;
    if (input.password !== undefined) {
      sharePasswords.set(id, input.password);
      share.password_protected = input.password !== '';
    }
    refreshSharedBadge(share.path);
    json(shareView(share));
    return;
  }
  if (url.pathname === '/api/v1/public-shares/open') {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const input = JSON.parse(raw);
    const share = [...publicShares.values()].find((share) => share.token === input.token);
    if (
      share === undefined ||
      (share.starts_at !== null && share.starts_at > modified) ||
      (share.expires_at !== null && share.expires_at <= modified)
    ) {
      json({ error: 'Ce partage est indisponible ou expiré.' }, 410);
      return;
    }
    if (share.password_protected && input.password === undefined) {
      json({ password_required: true });
      return;
    }
    if (share.password_protected && input.password !== sharePasswords.get(share.id)) {
      json({ error: 'Mot de passe invalide.' }, 403);
      return;
    }
    const grant = `grant-${share.id}-${publicShareGrants.size}`;
    publicShareGrants.set(grant, share.id);
    response.setHeader(
      'Set-Cookie',
      `lc_fixture_share=${grant}; Path=/api/v1/public-shares/${share.id}/; HttpOnly; SameSite=Strict`,
    );
    const file = entries.find((entry) => entry.path === share.path);
    json({
      password_required: false,
      id: share.id,
      entry: { ...file, path: file.name, id: 0, shared: false },
      settings: { ...previewSettings },
    });
    return;
  }
  const publicContentId = /^\/api\/v1\/public-shares\/(\d+)\/content$/.exec(url.pathname)?.[1];
  if (publicContentId !== undefined) {
    const id = Number(publicContentId);
    const grant = /(?:^|;\s*)lc_fixture_share=([^;]+)/.exec(request.headers.cookie ?? '')?.[1];
    const share = publicShares.get(id);
    if (publicShareGrants.get(grant) !== id || share === undefined) {
      json({ error: 'Rouvrez le partage.' }, 403);
      return;
    }
    const file = entries.find((entry) => entry.path === share.path);
    assert.equal(url.searchParams.get('etag'), file.etag);
    publicShareReads.push({ id, range: request.headers.range, method: request.method });
    let data = Buffer.from(text);
    if (file.name.endsWith('.pdf')) data = pdfBytes;
    let start = 0;
    let end = data.length - 1;
    const range = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range ?? '');
    if (range !== null) {
      start = Number(range[1]);
      if (range[2] !== '') end = Math.min(end, Number(range[2]));
    }
    const headers = {
      'Content-Type': 'application/octet-stream',
      'Content-Length': end - start + 1,
      ETag: `"${file.etag}"`,
      'Accept-Ranges': 'bytes',
      'Cache-Control': 'no-store',
    };
    if (range !== null) headers['Content-Range'] = `bytes ${start}-${end}/${data.length}`;
    response.writeHead(range === null ? 200 : 206, headers);
    if (request.method === 'HEAD') response.end();
    else response.end(data.subarray(start, end + 1));
    return;
  }
  if (url.pathname === '/api/v1/admin/account-links') {
    if (!mfaEnabled) {
      json({ error: 'Accès refusé.' }, 403);
      return;
    }
    if (request.method === 'GET') {
      json(Array.from(accountLinks.values()).map((record) => record.info));
      return;
    }
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const code = request.headers['x-litecloud-admin-code'];
    if (!/^24681[0-9]$/.test(code ?? '') || linkConfirmations.has(code)) {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    linkConfirmations.add(code);
    const input = JSON.parse(raw);
    const token = String(++accountLinkSequence).padStart(64, '0');
    const account = accounts.find((account) => account.username === input.username);
    const info = {
      id: `link-${accountLinkSequence}`,
      purpose: input.purpose,
      username: input.username,
      quota: input.quota ?? account.quota,
      created_at: modified,
      expires_at: modified + 60 * 86400,
      second_factor_required: account?.two_factor_enabled ?? false,
    };
    for (const [oldToken, record] of accountLinks) {
      if (record.info.username === input.username && record.info.purpose === input.purpose)
        accountLinks.delete(oldToken);
    }
    accountLinks.set(token, { info });
    json({ url: `${origin}/access#token=${token}`, expires_at: info.expires_at });
    return;
  }
  if (url.pathname.startsWith('/api/v1/admin/account-links/') && request.method === 'DELETE') {
    const code = request.headers['x-litecloud-admin-code'];
    if (!/^24681[0-9]$/.test(code ?? '') || linkConfirmations.has(code)) {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    linkConfirmations.add(code);
    const id = url.pathname.split('/').at(-1);
    for (const [token, record] of accountLinks) {
      if (record.info.id === id) accountLinks.delete(token);
    }
    response.writeHead(204);
    response.end();
    return;
  }
  if (
    url.pathname === '/api/v1/account-links/inspect' ||
    url.pathname === '/api/v1/account-links/accept'
  ) {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const input = JSON.parse(raw);
    const record = accountLinks.get(input.token);
    if (record === undefined) {
      json({ error: 'Ce lien est invalide, expiré ou déjà utilisé.' }, 410);
      return;
    }
    if (url.pathname.endsWith('/inspect')) {
      json(record.info);
      return;
    }
    if (record.info.second_factor_required && input.code !== '112233') {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    linkAcceptances.push({ username: record.info.username, purpose: record.info.purpose });
    accountLinks.delete(input.token);
    response.writeHead(204);
    response.end();
    return;
  }
  if (url.pathname === '/api/v1/upload-limits') {
    json({ max_file_bytes: 1073741824, max_chunks: 10000 });
    return;
  }
  const chunkPath = /^\/remote\.php\/dav\/uploads\/camille\/([^/]+)(?:\/([^/]+))?$/.exec(
    url.pathname,
  );
  if (chunkPath !== null) {
    const [, id, part] = chunkPath;
    assert.equal(request.headers['x-litecloud-request'], '1');
    chunkRequests.push({
      method: request.method,
      part,
      size: Number(request.headers['content-length'] ?? 0),
    });
    if (request.method === 'MKCOL') {
      chunkUploads.set(id, {
        destination: request.headers.destination,
        total: Number(request.headers['oc-total-length']),
        parts: new Map(),
        interrupted: false,
      });
      response.writeHead(201).end();
      return;
    }
    const upload = chunkUploads.get(id);
    if (request.method === 'DELETE') {
      chunkUploads.delete(id);
      response.writeHead(204).end();
      return;
    }
    assert(upload !== undefined);
    if (request.method === 'PUT') {
      if (Number(request.headers['content-length']) > 2 * 1024 * 1024) {
        request.resume();
        json({ error: 'Synthetic nginx body limit' }, 413);
        return;
      }
      let size = 0;
      for await (const chunk of request) size += chunk.length;
      upload.parts.set(part, size);
      if (part === '00002' && !upload.interrupted) {
        upload.interrupted = true;
        json({ error: 'Synthetic temporary unavailability' }, 503);
        return;
      }
      response.writeHead(201).end();
      return;
    }
    assert.equal(request.method, 'MOVE');
    assert.equal(request.headers['if-none-match'], '*');
    assert.equal(request.headers.overwrite, 'F');
    assert.equal(
      [...upload.parts.values()].reduce((sum, size) => sum + size, 0),
      upload.total,
    );
    const path = decodeURIComponent(upload.destination.split('/files/camille/')[1]);
    setTimeout(() => {
      entries.push({
        id: 2100,
        name: path.split('/').at(-1),
        path,
        size: upload.total,
        is_directory: false,
        modified,
        etag: 'chunk-fixture',
      });
      chunkUploads.delete(id);
      response.writeHead(201).end();
    }, 800);
    return;
  }
  if (url.pathname === '/api/v1/server') {
    json({ name: 'LiteCloud', version: '0.10.0', default_language: defaultLanguage });
    return;
  }
  if (url.pathname === '/api/v1/admin/language' && request.method === 'PATCH') {
    if (!loggedIn || !mfaEnabled || request.headers['x-litecloud-admin-code'] !== '654321') {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const update = JSON.parse(raw);
    assert(['en', 'fr'].includes(update.default_language));
    defaultLanguage = update.default_language;
    json({ default_language: defaultLanguage });
    return;
  }
  if (url.pathname === '/api/v1/preview-settings') {
    json(previewSettings);
    return;
  }
  if (url.pathname === '/api/v1/admin/preview-settings' && request.method === 'PATCH') {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    if (request.headers['x-litecloud-admin-code'] !== '654321') {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    Object.assign(previewSettings, JSON.parse(raw));
    json(previewSettings);
    return;
  }
  if (url.pathname === '/api/v1/trash' && request.method === 'GET') {
    trashListRequests++;
    json(trashEntries);
    return;
  }
  if (
    (url.pathname === '/api/v1/trash/restore' && request.method === 'POST') ||
    (url.pathname.startsWith('/api/v1/trash/') && request.method === 'DELETE')
  ) {
    assert.equal(request.headers['x-litecloud-request'], '1');
    let id = decodeURIComponent(url.pathname.split('/').at(-1));
    let action = 'purge';
    if (request.method === 'POST') {
      let raw = '';
      for await (const chunk of request) raw += chunk;
      id = JSON.parse(raw).id;
      action = 'restore';
    }
    trashMutations.push({ action, id });
    activeTrashMutations++;
    maximumTrashMutations = Math.max(maximumTrashMutations, activeTrashMutations);
    function finish() {
      activeTrashMutations--;
      if (action === 'restore' && id === 'trash-version-1') {
        json({ error: 'Un fichier existe déjà à cet emplacement.' }, 409);
        return;
      }
      const index = trashEntries.findIndex((entry) => entry.id === id);
      if (index === -1) {
        json({ error: 'Élément introuvable.' }, 404);
        return;
      }
      trashEntries.splice(index, 1);
      response.writeHead(204);
      response.end();
    }
    if (holdTrashMutation) {
      holdTrashMutation = false;
      pendingTrashMutation = finish;
    } else finish();
    return;
  }
  if (url.pathname === '/api/v1/trash' && request.method === 'POST') {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const { path } = JSON.parse(raw);
    const index = entries.findIndex((entry) => entry.path === path);
    assert(index >= 0 && request.headers['if-match'] === `"${entries[index].etag}"`);
    entries.splice(index, 1);
    deletions.push(path);
    response.writeHead(204);
    response.end();
    return;
  }
  if (url.pathname === '/api/v1/auth/me') {
    json(sessionUser(), loggedIn ? 200 : 401);
    return;
  }
  if (url.pathname === '/api/v1/auth/language' && request.method === 'PATCH') {
    if (!loggedIn) {
      json({ error: 'Connexion requise.' }, 401);
      return;
    }
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const update = JSON.parse(raw);
    assert([null, 'en', 'fr'].includes(update.preferred_language));
    preferredLanguage = update.preferred_language;
    response.writeHead(204).end();
    return;
  }
  if (url.pathname === '/api/v1/auth/totp') {
    json({ enabled: mfaEnabled, recovery_codes_remaining: mfaEnabled ? 10 : 0 });
    return;
  }
  if (url.pathname === '/api/v1/auth/totp/setup') {
    json({
      secret: 'JBSWY3DPEHPK3PXP',
      otpauth_url:
        'otpauth://totp/LiteCloud:camille?secret=JBSWY3DPEHPK3PXP&issuer=LiteCloud&algorithm=SHA1&digits=6&period=30',
    });
    return;
  }
  if (url.pathname === '/api/v1/auth/totp/confirm') {
    mfaEnabled = true;
    json({
      recovery_codes: Array.from(
        { length: 10 },
        (_, i) => '0000-0000-0000-0000-0000-' + String(i + 1).padStart(4, '0'),
      ),
    });
    return;
  }
  if (url.pathname === '/api/v1/auth/login') {
    json({ two_factor_required: true, challenge: 'ui-fixture-challenge' });
    return;
  }
  if (url.pathname === '/api/v1/auth/login/totp') {
    loggedIn = true;
    json(sessionUser());
    return;
  }
  if (url.pathname === '/api/v1/admin/users') {
    adminListRequests++;
    if (!mfaEnabled) json({ error: 'Accès refusé.' }, 403);
    else if (failUsage) json({ error: 'Statistiques temporairement indisponibles.' }, 503);
    else json(accounts.map((account) => ({ ...account, usage: accountUsage[account.username] })));
    return;
  }
  const usageUser = /^\/api\/v1\/admin\/users\/([^/]+)\/usage$/.exec(url.pathname)?.[1];
  if (usageUser !== undefined) {
    if (!mfaEnabled) {
      json({ error: 'Accès refusé.' }, 403);
      return;
    }
    usageRequests.push(usageUser);
    json(accountUsage[usageUser]);
    return;
  }
  if (url.pathname === '/api/v1/admin/users/alex/quota' && request.method === 'PATCH') {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    if (request.headers['x-litecloud-admin-code'] !== '123456') {
      json({ error: 'Code invalide ou déjà utilisé.' }, 403);
      return;
    }
    const update = JSON.parse(raw);
    adminUpdates.push(update);
    accounts.find((account) => account.username === 'alex').quota = update.quota;
    response.writeHead(204);
    response.end();
    return;
  }
  if (url.pathname === '/api/v1/quota') {
    quotaRequests++;
    json({ ...accountUsage.camille, quota: 10737418240 });
    return;
  }
  if (url.pathname === '/api/v1/files') {
    const parent = url.searchParams.get('path') ?? '';
    folderRequests.push(parent);
    const files = entries.filter(
      (entry) => entry.path.split('/').slice(0, -1).join('/') === parent,
    );
    if (holdFileList) pendingFileList = () => json(files);
    else json(files);
    return;
  }
  if (url.pathname === '/api/v1/folder-sizes') {
    const parent = url.searchParams.get('path') ?? '';
    sizeRequests.push(parent);
    const sizes = entries.filter(
      (entry) => entry.is_directory && entry.path.split('/').slice(0, -1).join('/') === parent,
    );
    json(
      sizes.map((entry) => {
        if (finishFolderSizes) {
          entry.size_status = 'ready';
          if (entry.path === 'Photos de famille') entry.size = 2480412;
        }
        return {
          path: entry.path,
          size: entry.size,
          size_status: entry.size_status ?? 'pending',
          etag: entry.etag,
        };
      }),
    );
    return;
  }
  if (
    (url.pathname === '/api/v1/move' || url.pathname === '/api/v1/copy') &&
    request.method === 'POST'
  ) {
    let raw = '';
    for await (const chunk of request) raw += chunk;
    const body = JSON.parse(raw);
    transfers.push({ endpoint: url.pathname, body, etag: request.headers['if-match'] });
    const source = entries.find((entry) => entry.path === body.from);
    if (
      source === undefined ||
      request.headers['if-match'] !== `"${source.etag}"` ||
      body.overwrite !== false
    ) {
      json({ error: 'Le fichier a changé.' }, 412);
      return;
    }
    if (entries.some((entry) => entry.path === body.to)) {
      json({ error: 'Un élément porte déjà ce nom dans le dossier de destination.' }, 409);
      return;
    }
    const changed = entries.filter(
      (entry) => entry.path === body.from || entry.path.startsWith(`${body.from}/`),
    );
    for (const entry of changed) {
      const path = body.to + entry.path.slice(body.from.length);
      if (url.pathname === '/api/v1/copy')
        entries.push({ ...entry, path, name: path.split('/').at(-1), id: entries.length + 1000 });
      else {
        entry.path = path;
        entry.name = path.split('/').at(-1);
      }
    }
    response.writeHead(204);
    response.end();
    return;
  }
  if (url.pathname === '/api/v1/auth/tokens') {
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
  if (url.pathname === '/api/v1/media') {
    const path = url.searchParams.get('path');
    const entry = entries.find((item) => item.path === path);
    mediaRequests.push({ path, method: request.method, range: request.headers.range });
    if (entry === undefined || url.searchParams.get('etag') !== entry.etag) {
      json({ error: 'Le fichier a changé.' }, 412);
      return;
    }
    let data = videoBytes;
    let type = 'video/mp4';
    if (path.endsWith('.wav')) {
      data = audioBytes;
      type = 'audio/wav';
    } else if (path.endsWith('.mkv')) {
      data = Buffer.from('not a supported media file');
      type = 'video/x-matroska';
    }
    const headers = {
      'Content-Type': type,
      'Content-Disposition': 'inline',
      'Accept-Ranges': 'bytes',
      etag: `"${entry.etag}"`,
    };
    if (request.method === 'HEAD') {
      response.writeHead(200, { ...headers, 'Content-Length': data.length });
      response.end();
      return;
    }
    const match = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range ?? '');
    if (match !== null) {
      const start = Number(match[1]);
      let end = data.length - 1;
      if (match[2] !== '') end = Math.min(end, Number(match[2]));
      response.writeHead(206, {
        ...headers,
        'Content-Range': `bytes ${start}-${end}/${data.length}`,
        'Content-Length': end - start + 1,
      });
      response.end(data.subarray(start, end + 1));
    } else {
      response.writeHead(200, { ...headers, 'Content-Length': data.length });
      response.end(data);
    }
    return;
  }
  if (url.pathname === '/api/v1/content') {
    const path = url.searchParams.get('path');
    const gallery = galleryFixtures.get(path);
    if (gallery !== undefined) {
      const pending = { path, aborted: false, finish: () => undefined };
      galleryRequests.push(pending);
      response.once('close', () => {
        pending.aborted = !response.writableEnded;
      });
      response.writeHead(200, {
        'Content-Type': 'application/octet-stream',
        etag: `"${gallery.entry.etag}"`,
        'Content-Length': gallery.bytes.length,
      });
      if (gallery.delayed) {
        response.write(gallery.bytes.subarray(0, 8));
        pending.finish = () => {
          if (!response.destroyed) response.end(gallery.bytes.subarray(8));
        };
      } else response.end(gallery.bytes);
      return;
    }
    if (url.searchParams.get('path')?.endsWith('Exemple.ts')) {
      response.writeHead(200, {
        'Content-Type': 'application/octet-stream',
        etag: '"fixture-code"',
        'Content-Length': Buffer.byteLength(codeText),
      });
      response.end(codeText);
      return;
    }
    if (url.searchParams.get('path') === 'Souvenir.png') {
      imageRequests.push(url.pathname);
      response.writeHead(200, {
        'Content-Type': 'application/octet-stream',
        etag: '"fixture-image"',
        'Content-Length': imageBytes.length,
      });
      response.end(imageBytes);
      return;
    }
    if (url.searchParams.get('path') === 'Les bonnes recettes.pdf') {
      const range = request.headers.range;
      pdfRequests.push(range ?? 'full');
      if (request.headers['if-match'] !== '"fixture-6"') {
        response.writeHead(412);
        response.end();
        return;
      }
      const headers = {
        'Content-Type': 'application/octet-stream',
        etag: '"fixture-6"',
        'Accept-Ranges': 'bytes',
      };
      if (range !== undefined) {
        const match = /^bytes=(\d+)-(\d+)$/.exec(range);
        assert(match !== null);
        const start = Number(match[1]);
        const end = Math.min(Number(match[2]), pdfBytes.length - 1);
        response.writeHead(206, {
          ...headers,
          'Content-Range': `bytes ${start}-${end}/${pdfBytes.length}`,
          'Content-Length': end - start + 1,
        });
        response.end(pdfBytes.subarray(start, end + 1));
      } else {
        response.writeHead(200, { ...headers, 'Content-Length': pdfBytes.length });
        response.flushHeaders();
        const timer = setTimeout(() => response.end(pdfBytes), 100);
        response.on('close', () => clearTimeout(timer));
      }
      return;
    }
    if (request.method === 'PUT') {
      const path = url.searchParams.get('path');
      let size = 0;
      for await (const chunk of request) size += chunk.length;
      uploads.push({ path, size, condition: request.headers['if-none-match'] });
      entries.push({
        id: 2000,
        name: path.split('/').at(-1),
        path,
        size,
        is_directory: false,
        modified,
        etag: 'uploaded-fixture',
      });
      response.writeHead(201);
      response.end();
      return;
    }
    response.writeHead(200, { 'Content-Type': 'application/octet-stream', etag: '"fixture-3"' });
    response.end(text);
    return;
  }
  if (vite !== null) {
    vite.middlewares(request, response, () => {
      response.writeHead(404);
      response.end();
    });
    return;
  }
  try {
    let path = resolve(dist, `.${decodeURIComponent(url.pathname)}`);
    if (
      url.pathname === '/' ||
      url.pathname === '/admin' ||
      url.pathname === '/profile' ||
      url.pathname === '/access' ||
      url.pathname === '/shares' ||
      url.pathname === '/s'
    )
      path = join(dist, 'index.html');
    if (!path.startsWith(dist + sep)) {
      response.writeHead(404);
      response.end();
      return;
    }
    const mime =
      {
        '.html': 'text/html',
        '.js': 'application/javascript',
        '.mjs': 'application/javascript',
        '.wasm': 'application/wasm',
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
let documentLoads = 0;
async function reloadPage() {
  const previous = documentLoads;
  await command('Page.reload');
  await until(() => documentLoads > previous, 'a new document after reload');
}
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
async function evaluate(expression, userGesture = false) {
  const result = await command('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
    userGesture,
  });
  if (result.exceptionDetails !== undefined)
    throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
  return result.result.value;
}
async function ready(expression) {
  return until(() => evaluate(expression), expression);
}
async function enterAdminCode(code) {
  await ready("document.querySelector('dialog[open] [name=admin-code]:not(:disabled)') !== null");
  await evaluate("document.querySelector('dialog[open] [name=admin-code]').focus()");
  await command('Input.insertText', { text: code });
}

function shareView(share) {
  const view = { ...share };
  delete view.token;
  view.status = 'active';
  if (share.suspended === true) view.status = 'suspended';
  else if (view.expires_at !== null && view.expires_at <= modified) view.status = 'expired';
  else if (view.starts_at !== null && view.starts_at > modified) view.status = 'scheduled';
  return view;
}

function refreshSharedBadge(path) {
  const file = entries.find((entry) => entry.path === path);
  file.shared = [...publicShares.values()].some(
    (share) =>
      share.path === path &&
      share.suspended !== true &&
      (share.expires_at === null || share.expires_at > modified),
  );
}

function fixtureShare(path, password = '', starts_at = null, expires_at = null) {
  const file = entries.find((entry) => entry.path === path);
  const id = ++publicShareSequence;
  const token = String(id).padStart(64, '0');
  const share = {
    id,
    entry_id: file.id,
    name: file.name,
    path,
    size: file.size,
    password_protected: password !== '',
    starts_at,
    expires_at,
    created_at: modified,
    token,
    url: `${origin}/s#token=${token}`,
  };
  publicShares.set(id, share);
  sharePasswords.set(id, password);
  refreshSharedBadge(path);
  return share;
}

async function checkTrashSelection() {
  async function navigate(label) {
    await evaluate(
      `Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes(${JSON.stringify(label)})).click()`,
    );
  }
  await navigate('Corbeille');
  await ready("document.querySelector('.trash-panel .empty-state h2') !== null");
  await screenshot('trash-empty.png');
  const fixtures = [
    ['trash-photo', 'Photos anciennes/Souvenir.jpg'],
    ['trash-version-1', 'Documents/Compte rendu.txt'],
    ['trash-version-2', 'Documents/Compte rendu.txt'],
    ['trash-projects', 'Projets anciens'],
    ['trash-notes', 'Notes à trier.txt'],
  ].map(([id, path], index) => ({ id, path, deleted_at: modified - index * 3600 }));
  trashEntries.push(...fixtures);
  await navigate('Mes fichiers');
  await ready("document.querySelector('.files-panel') !== null");
  await navigate('Corbeille');
  await ready("document.querySelectorAll('.trash-list li').length === 5");
  assert.equal(
    await evaluate(
      "Array.from(document.querySelectorAll('.trash-selection button')).every(button => button.disabled)",
    ),
    true,
    'Batch actions must stay disabled without a selection',
  );
  await evaluate(`(() => {
    const choices = document.querySelectorAll('.trash-list input');
    choices[0].click(); choices[1].click(); choices[3].click();
  })()`);
  await ready("document.querySelector('.trash-selection input').indeterminate === true");
  assert.equal(await evaluate("document.querySelectorAll('.trash-list input:checked').length"), 3);
  await screenshot('trash.png');
  const beforeList = trashListRequests;
  const beforeQuota = quotaRequests;
  holdTrashMutation = true;
  await evaluate(`(() => {
    const restore = document.querySelector('.trash-selection button');
    restore.click(); restore.click();
  })()`);
  await until(() => pendingTrashMutation !== null, 'held trash mutation');
  await ready(
    "document.querySelector('.trash-progress')?.textContent.includes('0 sur 3') === true",
  );
  assert.deepEqual(trashMutations, [{ action: 'restore', id: 'trash-photo' }]);
  assert.equal(
    await evaluate(
      "Array.from(document.querySelectorAll('.trash-panel input, .trash-panel button')).every(control => control.disabled)",
    ),
    true,
    'Selection and row actions must remain locked during a batch',
  );
  await screenshot('trash-restoring.png');
  pendingTrashMutation();
  pendingTrashMutation = null;
  await ready(
    "document.querySelector('.trash-result') !== null && document.querySelector('.trash-progress') === null",
  );
  await until(() => quotaRequests === beforeQuota + 1, 'quota refreshed after trash batch');
  assert.equal(trashListRequests, beforeList + 1, 'A batch must refresh the list once');
  assert.equal(maximumTrashMutations, 1, 'Trash mutations must never run in parallel');
  assert.deepEqual(trashMutations, [
    { action: 'restore', id: 'trash-photo' },
    { action: 'restore', id: 'trash-version-1' },
    { action: 'restore', id: 'trash-projects' },
  ]);
  assert.equal(await evaluate("document.querySelectorAll('.trash-list input:checked').length"), 1);
  assert.equal(
    await evaluate(
      "document.querySelector('.trash-list input:checked').closest('li').textContent.includes('Compte rendu.txt')",
    ),
    true,
  );
  assert.deepEqual(
    trashEntries.map((entry) => entry.id),
    ['trash-version-1', 'trash-version-2', 'trash-notes'],
  );
  assert.equal(
    await evaluate("document.querySelector('.trash-result').textContent.includes('existe déjà')"),
    true,
  );
  await screenshot('trash-conflict.png');
  await evaluate("document.querySelector('.trash-selection input').click()");
  await ready("document.querySelectorAll('.trash-list input:checked').length === 3");
  assert.equal(
    await evaluate("document.querySelector('.trash-selection input').indeterminate"),
    false,
  );
  await evaluate("document.querySelector('.trash-selection input').click()");
  await ready("document.querySelectorAll('.trash-list input:checked').length === 0");
  await evaluate("document.querySelector('.trash-selection input').click()");
  await ready("document.querySelectorAll('.trash-list input:checked').length === 3");
  await evaluate("document.querySelector('.trash-selection .danger-text').click()");
  await ready("document.querySelector('.trash-purge-dialog[open]') !== null");
  assert.equal(
    await evaluate(
      "document.querySelector('#trash-purge-title').textContent.includes('3 éléments')",
    ),
    true,
  );
  assert.equal(trashMutations.length, 3, 'Opening confirmation must not delete anything');
  await screenshot('trash-purge-dialog.png', '.trash-purge-dialog');
  await command('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await command('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await ready("document.querySelector('.trash-purge-dialog') === null");
  assert.equal(trashMutations.length, 3, 'Cancelling must preserve every selected entry');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  await evaluate('document.querySelector(\'[aria-label="Passer en mode clair"]\').click()');
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('trash-mobile.png');
  await evaluate("document.querySelector('.trash-list li:last-child .danger-text').click()");
  await ready("document.querySelector('.trash-purge-dialog[open]') !== null");
  assert.equal(
    await evaluate("document.querySelector('#trash-purge-title').textContent"),
    'Supprimer définitivement cet élément ?',
  );
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('trash-purge-mobile.png');
  await evaluate("document.querySelector('.trash-purge-dialog .primary').click()");
  await ready(
    "document.querySelectorAll('.trash-list li').length === 2 && document.querySelector('.trash-progress') === null",
  );
  assert.deepEqual(trashMutations.at(-1), { action: 'purge', id: 'trash-notes' });
  assert.equal(await evaluate("document.querySelectorAll('.trash-list input:checked').length"), 2);
  await evaluate("document.querySelector('.trash-selection .danger-text').click()");
  await ready("document.querySelector('.trash-purge-dialog[open]') !== null");
  assert.equal(
    await evaluate(
      "document.querySelector('#trash-purge-title').textContent.includes('2 éléments')",
    ),
    true,
  );
  await evaluate("document.querySelector('.trash-purge-dialog .primary').click()");
  await ready("document.querySelector('.trash-panel .empty-state h2') !== null");
  assert.deepEqual(trashMutations.slice(4), [
    { action: 'purge', id: 'trash-version-1' },
    { action: 'purge', id: 'trash-version-2' },
  ]);
  assert.equal(trashEntries.length, 0);
  assert.equal(maximumTrashMutations, 1);
  await evaluate('document.querySelector(\'[aria-label="Passer en mode sombre"]\').click()');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
}

async function checkPublicShares() {
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  const name = 'Cahier partagé.txt';
  entries.push({
    id: 7000,
    path: name,
    name,
    is_directory: false,
    size: Buffer.byteLength(text),
    modified,
    etag: 'fixture-share',
  });
  await command('Page.navigate', { url: origin });
  await ready("document.querySelector('.files-panel') !== null");
  await evaluate('document.querySelector(\'[aria-label="Vue grille"]\').click()');
  await ready('document.querySelector(\'.file-card-open[title="Cahier partagé.txt"]\') !== null');
  await fileAction(name, 'Partager par lien', '.share-manager');
  await ready("document.querySelector('.share-manager[open]') !== null");
  await ready(
    "document.querySelector('.share-collection-toolbar .primary:not(:disabled)') !== null",
  );
  await evaluate("document.querySelector('.share-collection-toolbar .primary').click()");
  await ready("document.querySelector('.share-edit-dialog[open]') !== null");
  await evaluate("document.querySelector('.share-password-choice input').click()");
  await ready("document.querySelector('.share-edit-dialog [name=password]') !== null");
  await evaluate("document.querySelector('.share-edit-dialog [name=password]').focus()");
  await command('Input.insertText', { text: 'fictional-share-password' });
  await screenshot('share-create-dialog.png', '.share-edit-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('share-create-mobile.png', '.share-edit-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await evaluate("document.querySelector('.share-edit-dialog form').requestSubmit()");
  await ready(
    "document.querySelector('.share-edit-dialog') === null && document.querySelector('.share-row') !== null",
  );
  const link = await evaluate("document.querySelector('.share-link-field input').value");
  assert.equal(new URL(link).search, '');
  assert(new URL(link).hash.startsWith('#token='));
  await screenshot('share-manager.png', '.share-manager');
  await evaluate('document.querySelector(\'[aria-label="Fermer les partages"]\').click()');
  await ready(
    'document.querySelector(\'[aria-label="Gérer les partages de Cahier partagé.txt"]\') !== null',
  );
  await screenshot('files-shared-grid.png');
  await evaluate(
    'document.querySelector(\'[aria-label="Gérer les partages de Cahier partagé.txt"]\').click()',
  );
  await ready("document.querySelector('.share-manager[open] .share-row') !== null");
  await evaluate('document.querySelector(\'[aria-label="Fermer les partages"]\').click()');
  await ready("document.querySelector('.share-manager') === null");
  await evaluate('document.querySelector(\'[aria-label="Vue liste"]\').click()');
  await ready("document.querySelector('.file-row .file-share-badge') !== null");
  await screenshot('files-shared-list.png');
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mes partages')).click()",
  );
  await ready("document.querySelector('.shares-page .share-row') !== null");
  assert.equal(await evaluate('location.pathname'), '/shares');
  await reloadPage();
  await ready("document.querySelector('.shares-page .share-row') !== null");
  await screenshot('my-shares.png');
  await evaluate("document.querySelector('.share-row .button-row button').click()");
  await ready("document.querySelector('.share-edit-dialog[open]') !== null");
  await evaluate(`(() => { const form = document.querySelector('.share-edit-dialog form');
    form.querySelector('[name=starts_at]').value = '2031-04-12T18:30';
    form.querySelector('[name=expires_at]').value = '2030-04-12T18:30'; form.requestSubmit(); })()`);
  await ready("document.querySelector('.share-edit-dialog [role=alert]') !== null");
  assert.equal(publicShares.size, 1);
  await evaluate(`(() => { const form = document.querySelector('.share-edit-dialog form');
    form.querySelector('[name=starts_at]').value = ''; form.querySelector('[name=expires_at]').value = '';
    form.requestSubmit(); })()`);
  await ready("document.querySelector('.share-edit-dialog') === null");
  assert.equal(await evaluate("document.querySelector('.share-link-field input').value"), link);
  const beforeRequests = requestPaths.length;
  const beforeReads = publicShareReads.length;
  loggedIn = false;
  await command('Page.navigate', { url: link });
  await ready("document.querySelector('.public-share [name=password]') !== null");
  assert.equal(
    publicShareReads.length,
    beforeReads,
    'Protected shares must not request file bytes before unlocking',
  );
  assert.equal(
    await evaluate(
      "document.querySelector('.public-share').textContent.includes('Cahier partagé.txt')",
    ),
    false,
  );
  assert(
    !requestPaths
      .slice(beforeRequests)
      .some((path) => path.startsWith('/api/v1/auth/') || path === '/api/v1/preview-settings'),
  );
  await screenshot('public-share-password.png');
  await evaluate("document.querySelector('.public-share [name=password]').focus()");
  await command('Input.insertText', { text: 'wrong-password' });
  await evaluate("document.querySelector('.public-share form').requestSubmit()");
  await ready("document.querySelector('.public-share [role=alert]') !== null");
  await evaluate("document.querySelector('.public-share [name=password]').focus()");
  await command('Input.insertText', { text: 'fictional-share-password' });
  await evaluate("document.querySelector('.public-share form').requestSubmit()");
  await ready("document.querySelector('.public-share .text-preview') !== null");
  assert.equal(
    await evaluate(
      "document.querySelector('.public-share .text-preview').textContent.includes('<script>')",
    ),
    true,
  );
  assert.equal(await evaluate('window.fixtureExecuted === undefined'), true);
  assert(publicShareReads.length > beforeReads);
  await screenshot('public-share-text.png');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('public-share-mobile.png');
  const pdf = entries.find((entry) => entry.name.endsWith('.pdf'));
  const pdfShare = fixtureShare(pdf.path);
  const pdfAutomaticLimit = previewSettings.pdf_auto_bytes;
  previewSettings.pdf_auto_bytes = 0;
  const privatePdfReads = pdfRequests.length;
  await command('Page.navigate', { url: pdfShare.url });
  await ready("document.querySelector('.public-share .preview-unavailable button') !== null");
  await evaluate("document.querySelector('.public-share .preview-unavailable button').click()");
  await ready("document.querySelector('.public-share .pdf-preview .page canvas') !== null");
  assert.equal(
    pdfRequests.length,
    privatePdfReads,
    'Public PDF previews must not request the owner content API',
  );
  assert(publicShareReads.some((read) => read.id === pdfShare.id && read.range !== undefined));
  await screenshot('public-share-pdf-mobile.png');
  previewSettings.pdf_auto_bytes = pdfAutomaticLimit;
  pdfShare.suspended = true;
  refreshSharedBadge(pdf.path);
  loggedIn = true;
  await command('Page.navigate', { url: `${origin}/shares` });
  await ready("document.querySelectorAll('.shares-page .share-row').length === 2");
  await ready(
    "document.querySelector('.share-status[data-status=suspended]')?.textContent === 'Suspendu'",
  );
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('my-shares-mobile.png');
  const target = `Array.from(document.querySelectorAll('.share-row')).find(row => row.querySelector('strong').textContent === 'Cahier partagé.txt')`;
  await evaluate(`${target}.querySelector('.danger-text').click()`);
  await ready("document.querySelector('.share-revoke-dialog[open]') !== null");
  await evaluate("document.querySelector('.share-revoke-dialog .primary').click()");
  await ready(
    "document.querySelectorAll('.share-row').length === 1 && document.querySelector('.share-revoke-dialog') === null",
  );
  await command('Page.navigate', { url: link });
  await ready("document.querySelector('.public-share [role=alert]') !== null");
  assert.equal(await evaluate("document.querySelector('.public-share-file') === null"), true);
  const token = new URL(link).hash.slice('#token='.length);
  assert(
    requestPaths.every((path) => !path.includes(token)),
    'Share secrets must stay out of HTTP request URLs',
  );
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await command('Page.navigate', { url: origin });
  await ready("document.querySelector('.workspace') !== null");
}

async function generateAccountLink(username, code, invite = false) {
  if (invite) {
    await evaluate(
      "Array.from(document.querySelectorAll('.admin-heading-actions button')).find(button => button.textContent.includes('Inviter')).click()",
    );
  } else {
    await evaluate(
      `document.querySelector('[aria-label="Générer un lien de réinitialisation pour ${username}"]').click()`,
    );
  }
  await ready("document.querySelector('.admin-link-dialog[open]') !== null");
  if (invite) {
    await evaluate(`(() => {
      const form = document.querySelector('.admin-link-dialog form');
      form.querySelector('[name=username]').value = ${JSON.stringify(username)};
      form.querySelector('[name=quota]').value = '25';
    })()`);
  }
  const before = accountLinks.size;
  await evaluate("document.querySelector('.admin-link-dialog form').requestSubmit()");
  assert.equal(
    accountLinks.size,
    before,
    'Issuing an access link requires an explicit admin confirmation',
  );
  await enterAdminCode(code);
  await evaluate("document.querySelector('.admin-link-dialog form').requestSubmit()");
  await ready("document.querySelector('.admin-generated-link [name=access-link]') !== null");
  const link = await evaluate("document.querySelector('[name=access-link]').value");
  assert.equal(new URL(link).search, '');
  assert(new URL(link).hash.startsWith('#token='));
  await screenshot('admin-generated-access-link.png', '.admin-link-dialog');
  await evaluate("document.querySelector('.admin-generated-link .button-row button').click()");
  await ready("document.querySelector('.admin-link-dialog') === null");
  return link;
}

async function checkAccountLinks() {
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await command('Page.navigate', { url: `${origin}/admin` });
  await ready("document.querySelectorAll('.admin-account').length === 3");
  const invitation = await generateAccountLink('charlie', '246810', true);
  await ready(
    "document.querySelector('.admin-pending-links')?.textContent.includes('charlie') === true",
  );
  const reset = await generateAccountLink('camille', '246811');
  await ready("document.querySelectorAll('.admin-pending-links li').length === 2");
  await evaluate(
    'document.querySelector(\'[aria-label="Révoquer le lien pour charlie"]\').click()',
  );
  await ready("document.querySelector('.admin-link-dialog[open] form') !== null");
  await enterAdminCode('246812');
  await evaluate("document.querySelector('.admin-link-dialog form').requestSubmit()");
  await ready(
    "document.querySelectorAll('.admin-pending-links li').length === 1 && document.querySelector('.admin-link-dialog') === null",
  );
  const secondInvitation = await generateAccountLink('charlie', '246813', true);
  await command('Page.navigate', { url: invitation });
  await ready("document.querySelector('.account-access [role=alert]') !== null");
  assert.equal(
    await evaluate('location.hash'),
    '',
    'The secret must be removed from the address bar',
  );
  assert.equal(await evaluate("document.querySelector('.account-access form') === null"), true);
  await command('Page.navigate', { url: secondInvitation });
  await ready("document.querySelector('.account-access form') !== null");
  assert.equal(await evaluate('location.hash'), '');
  assert.equal(await evaluate('location.search'), '');
  assert.equal(
    await evaluate("document.querySelector('.account-access .notice strong').textContent"),
    'charlie',
  );
  assert.equal(linkAcceptances.length, 0, 'Inspecting a link must not create a user');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('invitation-mobile.png');
  await evaluate(`(() => {
    const form = document.querySelector('.account-access form');
    form.querySelector('[name=password]').value = 'fictional-password-1234';
    form.querySelector('[name=confirm]').value = 'different-password'; form.requestSubmit();
  })()`);
  await ready(
    "document.querySelector('.account-access [role=alert]')?.textContent.includes('diffèrent') === true",
  );
  assert.equal(linkAcceptances.length, 0);
  await evaluate(`(() => {
    const form = document.querySelector('.account-access form');
    form.querySelector('[name=confirm]').value = 'fictional-password-1234'; form.requestSubmit();
  })()`);
  await ready(
    "document.querySelector('#account-access-title')?.textContent.includes('enregistré') === true",
  );
  assert.deepEqual(linkAcceptances, [{ username: 'charlie', purpose: 'invite' }]);
  await command('Page.navigate', { url: reset });
  await ready("document.querySelector('.account-access [name=code]') !== null");
  await evaluate(`(() => {
    const form = document.querySelector('.account-access form');
    form.querySelector('[name=password]').value = 'another-fictional-password';
    form.querySelector('[name=confirm]').value = 'another-fictional-password';
    form.querySelector('[name=code]').value = '000000'; form.requestSubmit();
  })()`);
  await ready("document.querySelector('.account-access [role=alert]') !== null");
  assert.equal(
    linkAcceptances.length,
    1,
    'Resetting a protected account requires its existing second factor',
  );
  await screenshot('reset-password-mobile.png');
  await evaluate(`(() => {
    const form = document.querySelector('.account-access form');
    form.querySelector('[name=code]').value = '112233'; form.requestSubmit();
  })()`);
  await ready(
    "document.querySelector('#account-access-title')?.textContent.includes('enregistré') === true",
  );
  assert.deepEqual(linkAcceptances[1], { username: 'camille', purpose: 'password_reset' });
  for (const link of [invitation, secondInvitation, reset]) {
    const token = new URLSearchParams(new URL(link).hash.slice(1)).get('token');
    assert(
      requestPaths.every((path) => !path.includes(token)),
      'No request URL may contain an access token',
    );
  }
  await command('Page.navigate', { url: origin });
  await ready("document.querySelector('.workspace') !== null");
}
async function clickPreviewArrow(selector) {
  const bounds = await evaluate(`(() => {
    const rect = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
    return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
  })()`);
  const pointer = { x: bounds.x + bounds.width / 2, y: bounds.y + bounds.height / 4 };
  await command('Input.dispatchMouseEvent', { type: 'mouseMoved', ...pointer });
  await command('Input.dispatchMouseEvent', {
    type: 'mousePressed',
    ...pointer,
    button: 'left',
    clickCount: 1,
  });
  const pressedY = await evaluate(
    `document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect().y`,
  );
  assert(Math.abs(pressedY - bounds.y) < 1, 'A gallery arrow must not move away on pointer press');
  await command('Input.dispatchMouseEvent', {
    type: 'mouseReleased',
    ...pointer,
    button: 'left',
    clickCount: 1,
  });
}
async function galleryArrowBounds() {
  return evaluate(`Array.from(document.querySelectorAll('.preview-stage > button')).map(button => {
    const rect = button.getBoundingClientRect();
    return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
  })`);
}
async function checkGalleryNavigation() {
  const pictures = await evaluate(`(() => {
    return [[600, 900], [900, 400]].map(([width, height]) => {
      const canvas = document.createElement('canvas');
      canvas.width = width; canvas.height = height;
      const context = canvas.getContext('2d');
      context.fillStyle = '#d3e1df'; context.fillRect(0, 0, width, height);
      context.fillStyle = '#608c7c'; context.fillRect(0, height / 2, width, height / 2);
      context.fillStyle = '#eef1e4'; context.beginPath();
      context.arc(width / 2, height / 3, 80, 0, Math.PI * 2); context.fill();
      return canvas.toDataURL('image/png').split(',')[1];
    });
  })()`);
  const portrait = Buffer.from(pictures[0], 'base64');
  const landscape = Buffer.from(pictures[1], 'base64');
  const names = [
    'Galerie 01 - Portrait.png',
    'Galerie 02 - Une photo dont le chargement reste en attente avec un nom très long.png',
    'Galerie 03 - Paysage.png',
    'Galerie 04 - Grande image.png',
    'Galerie 05 - Image illisible.png',
  ];
  for (const [index, name] of names.entries()) {
    const bytes = [portrait, portrait, landscape, portrait, Buffer.from('invalid image')][index];
    const entry = {
      id: 501 + index,
      name,
      path: name,
      is_directory: false,
      modified,
      etag: `gallery-${index}`,
      size: bytes.length,
    };
    if (index >= 3) entry.size = 30 * 1024 * 1024;
    entries.push(entry);
    galleryFixtures.set(name, { entry, bytes, delayed: index === 1 });
  }
  await reloadPage();
  await ready(`document.querySelector('.file-card-open[title="${names[0]}"]') !== null`);
  await evaluate(`document.querySelector('.file-card-open[title="${names[0]}"]').click()`);
  await ready("document.querySelector('.preview-image[data-ready=true]')?.naturalHeight === 900");
  await evaluate(`Promise.all(document.querySelector('.preview-dialog').getAnimations()
    .map(animation => animation.finished))`);
  const bounds = await galleryArrowBounds();
  await evaluate("window.fixtureGalleryDialog = document.querySelector('.preview-dialog')");
  await screenshot('gallery-portrait.png', '.preview-dialog');
  await clickPreviewArrow('.preview-next');
  await until(
    () => galleryRequests.some((request) => request.path === names[1]),
    'slow image request',
  );
  await ready("document.querySelector('.preview-loading[role=status]') !== null");
  const abandoned = galleryRequests.find((request) => request.path === names[1]);
  assert.equal(await evaluate("document.querySelector('.preview-unavailable') === null"), true);
  assert.deepEqual(
    await galleryArrowBounds(),
    bounds,
    'Loading and a long title must not move the arrows',
  );
  assert.equal(await evaluate("document.activeElement.matches('.preview-next')"), true);
  await screenshot('gallery-loading.png', '.preview-dialog');
  await clickPreviewArrow('.preview-next');
  await ready("document.querySelector('.preview-image[data-ready=true]')?.naturalWidth === 900");
  await until(() => abandoned.aborted, 'abandoned image download cancellation');
  abandoned.finish();
  assert.equal(await evaluate("document.querySelector('.preview-image').alt"), names[2]);
  assert.deepEqual(
    await galleryArrowBounds(),
    bounds,
    'Portrait and landscape must share stable controls',
  );
  assert.equal(
    await evaluate("window.fixtureGalleryDialog === document.querySelector('.preview-dialog')"),
    true,
  );
  await clickPreviewArrow('.preview-next');
  await ready("document.querySelector('.preview-unavailable button') !== null");
  assert(
    !galleryRequests.some((request) => request.path === names[3]),
    'Large images must still wait for approval',
  );
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.preview-image[data-ready=true]') !== null");
  await clickPreviewArrow('.preview-next');
  await ready("document.querySelector('.preview-unavailable button') !== null");
  assert(
    !galleryRequests.some((request) => request.path === names[4]),
    'Approval must not carry over to the next image',
  );
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.preview-content [role=alert]') !== null");
  assert.deepEqual(await galleryArrowBounds(), bounds, 'An image error must not move the arrows');
  await evaluate(`document.querySelector('.preview-dialog').dispatchEvent(
    new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }))`);
  await ready(
    `document.querySelector('#preview-title')?.textContent === ${JSON.stringify(names[3])}`,
  );
  await ready("document.querySelector('.preview-unavailable button') !== null");
  await clickPreviewArrow('.preview-previous');
  await ready("document.querySelector('.preview-image[data-ready=true]')?.naturalWidth === 900");
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  await command('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 1 });
  const mobileBounds = await galleryArrowBounds();
  assert(mobileBounds.every((button) => button.width >= 40 && button.height >= 44));
  const previous = mobileBounds[0];
  const touchPoints = [{ x: previous.x + previous.width / 2, y: previous.y + previous.height / 4 }];
  await command('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
  assert.deepEqual(
    await galleryArrowBounds(),
    mobileBounds,
    'Touch press must not move the arrows',
  );
  await command('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await ready(
    `document.querySelector('#preview-title')?.textContent === ${JSON.stringify(names[1])}`,
  );
  await ready("document.querySelector('.preview-loading') !== null");
  assert.deepEqual(
    await galleryArrowBounds(),
    mobileBounds,
    'Mobile loading must preserve the arrow positions',
  );
  await screenshot('gallery-loading-mobile.png', '.preview-dialog');
  await clickPreviewArrow('.preview-previous');
  await ready("document.querySelector('.preview-image[data-ready=true]')?.naturalHeight === 900");
  await screenshot('gallery-portrait-mobile.png', '.preview-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 844,
    height: 390,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(
    await evaluate(`(() => {
    const image = document.querySelector('.preview-image').getBoundingClientRect();
    const content = document.querySelector('.preview-content').getBoundingClientRect();
    return image.top >= content.top && image.bottom <= content.bottom
      && document.querySelector('.preview-footer').getBoundingClientRect().bottom <= innerHeight;
  })()`),
    true,
    'The image and controls must fit a short viewport',
  );
  await screenshot('gallery-landscape-mobile.png', '.preview-dialog');
  await evaluate("document.querySelector('.preview-close').click()");
  await until(
    () =>
      galleryRequests
        .filter((request) => request.path === names[1])
        .every((request) => request.aborted),
    'all skipped image requests to be cancelled',
  );
  await command('Emulation.setTouchEmulationEnabled', { enabled: false });
}
async function screenshot(name, selector) {
  const metrics = await command('Page.getLayoutMetrics');
  let clip = {
    x: 0,
    y: 0,
    width: metrics.cssLayoutViewport.clientWidth,
    height: metrics.cssContentSize.height,
    scale: 1,
  };
  if (selector !== undefined) {
    clip = await evaluate(`(() => {
      const rect = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
      return { x: rect.x + scrollX, y: rect.y + scrollY, width: rect.width, height: rect.height, scale: 1 };
    })()`);
  }
  const { data } = await command('Page.captureScreenshot', {
    captureBeyondViewport: true,
    clip,
  });
  writeFileSync(join(output, name), Buffer.from(data, 'base64'));
}
async function fileAction(name, action, dialog = '.transfer-dialog') {
  await evaluate(`(() => {
    const card = Array.from(document.querySelectorAll('.file-card-open'))
      .find(button => button.title === ${JSON.stringify(name)}).closest('.file-card');
    card.querySelector('summary').click();
    Array.from(card.querySelectorAll('.action-menu button'))
      .find(button => button.textContent.trim() === ${JSON.stringify(action)}).click();
  })()`);
  await ready(`document.querySelector(${JSON.stringify(`${dialog}[open]`)}) !== null`);
}
async function beginDrag(name, target) {
  await evaluate(`(() => {
    const item = Array.from(document.querySelectorAll('.file-card-open, .file-label'))
      .find(button => button.title === ${JSON.stringify(name)});
    const source = item.closest('.file-row')?.querySelector('.file-drag-handle') ?? item;
    window.fixtureDrag = new DataTransfer();
    source.dispatchEvent(new DragEvent('dragstart', { bubbles: true, cancelable: true,
      dataTransfer: window.fixtureDrag }));
    const target = ${target};
    target.dispatchEvent(new DragEvent('dragenter', { bubbles: true, cancelable: true,
      dataTransfer: window.fixtureDrag }));
    target.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true,
      dataTransfer: window.fixtureDrag }));
  })()`);
  await ready("document.querySelector('[data-drop-target=true]') !== null");
}
async function finishDrag(target) {
  await evaluate(`(${target}).dispatchEvent(new DragEvent('drop', {
    bubbles: true, cancelable: true, dataTransfer: window.fixtureDrag
  }))`);
  await ready("document.querySelector('.transfer-dialog[open]') !== null");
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
    if (message.method === 'Page.domContentEventFired') documentLoads++;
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
  await command('Page.addScriptToEvaluateOnNewDocument', {
    source: `window.fixtureCsp = []; document.addEventListener('securitypolicyviolation', event => {
      window.fixtureCsp.push({ directive: event.violatedDirective, blocked: event.blockedURI,
        source: event.sourceFile, line: event.lineNumber, sample: event.sample });
    });`,
  });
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
  assert.equal(await evaluate('document.documentElement.lang'), 'en');
  await evaluate(`(() => {
    const selector = document.querySelector('.language-select');
    selector.value = 'fr';
    selector.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await ready("document.documentElement.lang === 'fr'");
  assert.equal(preferredLanguage, 'fr');
  assert.equal(await evaluate("localStorage.getItem('litecloud-language')"), null);
  assert.equal(await evaluate("document.querySelector('h1').textContent.trim()"), 'Mes fichiers.');
  await evaluate("localStorage.setItem('litecloud-language', 'fr')");
  assert.equal(
    await evaluate(
      "document.querySelector('.main-navigation').textContent.includes('Administration')",
    ),
    false,
  );
  assert(
    !assetRequests.some((path) => path.includes('admin-page')),
    'Admin code must stay unloaded for a session without 2FA',
  );
  assert(
    !assetRequests.some((path) => path.includes('profile-page') || path.includes('security-panel')),
    'Profile and security code must stay lazy while browsing files',
  );
  await ready("document.querySelector('.storage-meter progress') !== null");
  await ready(
    "document.querySelector('.workspace-sidebar .server-version')?.textContent.includes('v0.10.0') === true",
  );
  await screenshot('files-list.png');
  const initialSizeRequests = folderRequests.length;
  await ready(
    "Array.from(document.querySelectorAll('.file-size')).some(cell => cell.textContent === 'Calcul en cours…')",
  );
  await ready(
    "Array.from(document.querySelectorAll('.file-size')).some(cell => cell.textContent === '≈ 2 Kio')",
  );
  finishFolderSizes = true;
  await ready(
    "!Array.from(document.querySelectorAll('.file-size')).some(cell => cell.textContent.includes('Calcul en cours'))",
  );
  assert(sizeRequests.length >= 1, 'folder sizes should refresh progressively');
  assert.equal(
    folderRequests.length,
    initialSizeRequests,
    'size refresh must not relist the filesystem',
  );
  await ready("!document.querySelector('.folder-location .refresh-button').disabled");
  await command('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
  });
  const requestsBeforeRefresh = folderRequests.length;
  await evaluate("document.querySelector('.folder-location .refresh-button').click()");
  await until(
    () => folderRequests.length === requestsBeforeRefresh + 1,
    'one explicit folder refresh',
  );
  await ready("document.querySelectorAll('tbody tr').length === 7");
  assert.equal(
    await evaluate(
      "document.querySelector('.folder-location .refresh-button').getAttribute('aria-busy')",
    ),
    'true',
    'Even an immediate response must leave perceptible refresh feedback',
  );
  assert.equal(
    await evaluate(
      "getComputedStyle(document.querySelector('.refresh-button .icon')).animationName",
    ),
    'spin',
  );
  await ready("!document.querySelector('.folder-location .refresh-button').disabled");
  holdFileList = true;
  await evaluate("document.querySelector('.folder-location .refresh-button').click()");
  await until(() => pendingFileList !== null, 'controlled slow folder response');
  await evaluate(`new Promise(done => document.querySelector('.refresh-button .icon')
    .addEventListener('animationiteration', () => done(true), { once: true }))`);
  assert.equal(
    await evaluate(
      "document.querySelector('.folder-location .refresh-button').getAttribute('aria-busy')",
    ),
    'true',
    'Refresh must stay busy until the actual response arrives',
  );
  await evaluate("document.querySelector('.folder-location .refresh-button').click()");
  assert.equal(
    folderRequests.length,
    requestsBeforeRefresh + 2,
    'Busy refreshes must not multiply requests',
  );
  holdFileList = false;
  pendingFileList();
  pendingFileList = null;
  await ready("!document.querySelector('.folder-location .refresh-button').disabled");
  await ready("document.querySelectorAll('tbody tr').length === 7");
  await command('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
  });
  assert.equal(
    await evaluate(
      "getComputedStyle(document.querySelector('.refresh-button .icon')).animationName",
    ),
    'none',
    'Reduced motion preferences must be respected',
  );
  assert.equal(
    await evaluate(
      "Array.from(document.querySelectorAll('.file-label')).every(button => !button.draggable && getComputedStyle(button).cursor === 'pointer')",
    ),
    true,
    'File names must retain their ordinary pointer cursor and must not initiate a drag',
  );
  assert.equal(
    await evaluate(
      "Array.from(document.querySelectorAll('.file-row [draggable=true]')).every(element => element.matches('.file-drag-handle'))",
    ),
    true,
    'Only the dedicated handle may initiate a list drag',
  );
  await ready("getComputedStyle(document.querySelector('.file-drag-handle')).opacity === '0'");
  const fileNamePosition = await evaluate(
    "document.querySelector('.file-name').getBoundingClientRect().x",
  );
  const rowPoint = await evaluate(
    "(() => { const rect = document.querySelector('.file-label').getBoundingClientRect(); return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 }; })()",
  );
  await command('Input.dispatchMouseEvent', { type: 'mouseMoved', ...rowPoint });
  await ready("getComputedStyle(document.querySelector('.file-drag-handle')).opacity === '1'");
  assert.equal(
    await evaluate("getComputedStyle(document.querySelector('.file-drag-handle')).cursor"),
    'grab',
  );
  assert.equal(
    await evaluate("document.querySelector('.file-name').getBoundingClientRect().x"),
    fileNamePosition,
    'Showing a handle must not shift the name',
  );
  await screenshot('files-drag-handle-hover.png', '.table-scroll');
  await command('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 5 });
  await ready("getComputedStyle(document.querySelector('.file-drag-handle')).opacity === '0'");
  await evaluate("document.querySelector('.file-drag-handle').focus()");
  await ready("getComputedStyle(document.querySelector('.file-drag-handle')).opacity === '1'");
  assert.equal(await evaluate("document.activeElement.matches('.file-drag-handle')"), true);
  await command('Page.bringToFront');
  await command('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Enter',
    code: 'Enter',
    windowsVirtualKeyCode: 13,
    text: '\r',
    unmodifiedText: '\r',
  });
  await command('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Enter',
    code: 'Enter',
    windowsVirtualKeyCode: 13,
  });
  await ready("document.querySelector('.transfer-dialog[open]') !== null");
  await evaluate(
    "Array.from(document.querySelectorAll('.transfer-dialog button')).find(button => button.textContent.trim() === 'Annuler').click()",
  );
  await ready("document.querySelector('.transfer-dialog') === null");
  assert.equal(
    transfers.length,
    0,
    'Keyboard access to the handle must not move anything before confirmation',
  );
  await evaluate("document.querySelector('[role=combobox]').click()");
  await ready("document.querySelectorAll('[role=option]').length === 3");
  await screenshot('sort-menu.png');
  await evaluate(`(() => {
    const select = document.querySelector('[role=combobox]');
    select.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  })()`);
  await ready(
    "document.querySelector('[role=option][data-active=true]').textContent.includes('Plus récents')",
  );
  await evaluate(
    "document.querySelector('[role=combobox]').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))",
  );
  await ready(
    "document.querySelector('[role=listbox]') === null && document.querySelector('[role=combobox]').textContent.includes('Plus récents')",
  );
  assert.equal(await evaluate("document.activeElement.getAttribute('role')"), 'combobox');
  await evaluate("document.querySelector('[role=combobox]').click()");
  await ready("document.querySelector('[role=listbox]') !== null");
  await evaluate(
    "document.querySelector('[role=combobox]').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))",
  );
  await ready("document.querySelector('[role=listbox]') === null");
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
  await evaluate(`(() => {
    window.fixturePreviewDialog = document.querySelector('.preview-dialog');
    window.fixturePreviewNext = document.querySelector('.preview-next');
  })()`);
  await clickPreviewArrow('.preview-previous');
  await ready(
    "document.querySelector('#preview-title')?.textContent === 'Les bonnes recettes.pdf'",
  );
  assert.equal(
    await evaluate(`window.fixturePreviewDialog === document.querySelector('.preview-dialog')
      && window.fixturePreviewNext === document.querySelector('.preview-next')`),
    true,
    'Gallery navigation must preserve the dialog and its controls',
  );
  assert.equal(pdfRequests.length, 0, 'large PDF content must wait for explicit approval');
  assert(
    !assetRequests.some((path) => path.includes('/pdf-preview')),
    'the PDF viewer should stay lazy before approval',
  );
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.pdfViewer .page canvas') !== null");
  assert(
    pdfRequests.some((range) => range.startsWith('bytes=')),
    'PDF.js should request ranges',
  );
  await ready("document.querySelector('.pdf-page-number').textContent.includes('3')");
  await evaluate(`(() => {
    const input = document.querySelector('.pdf-search input');
    input.value = 'LiteCloud'; input.dispatchEvent(new Event('input', {bubbles: true}));
  })()`);
  await evaluate("document.querySelector('.pdf-search').requestSubmit()");
  await ready("document.querySelector('.pdfViewer .textLayer .highlight') !== null");
  const pdfWidth = await evaluate(
    "document.querySelector('.pdfViewer .page').getBoundingClientRect().width",
  );
  await evaluate('document.querySelector(\'[aria-label="Agrandir le PDF"]\').click()');
  await ready(
    `document.querySelector('.pdfViewer .page').getBoundingClientRect().width > ${pdfWidth}`,
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.pdf-toolbar button')).find(button => button.textContent === 'Largeur').click()",
  );
  await screenshot('pdf-preview.png');
  await evaluate(
    "document.querySelector('.pdf-scroll-container').scrollTop = document.querySelector('.pdfViewer .page').offsetHeight + 20",
  );
  await ready('document.querySelector(\'.pdfViewer [data-page-number="2"] canvas\') !== null');
  await evaluate("document.querySelector('.preview-close').click()");
  await ready("document.querySelector('.preview-dialog') === null");
  assert.equal(
    await evaluate(
      "getComputedStyle(document.querySelector('.workspace-sidebar')).backgroundColor",
    ),
    'rgb(25, 62, 50)',
    'loading the PDF viewer must not change the sidebar background',
  );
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
  const photoTarget = `Array.from(document.querySelectorAll('.file-card-open'))
    .find(button => button.title === 'Photos de famille').closest('.file-card')`;
  // A foreign drag payload cannot designate an account's source file.
  await evaluate(`(() => {
    const transfer = new DataTransfer();
    transfer.setData('application/x-litecloud-file', 'move');
    (${photoTarget}).dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true,
      dataTransfer: transfer }));
  })()`);
  assert.equal(await evaluate("document.querySelector('.transfer-dialog') === null"), true);
  assert.equal(transfers.length, 0);
  await beginDrag('Notes du jour.txt', photoTarget);
  assert.equal(
    await evaluate("document.querySelector('.drop-overlay') === null"),
    true,
    'An internal move must not display the upload overlay',
  );
  await screenshot('file-drop-target.png');
  await finishDrag(photoTarget);
  await ready(
    "document.querySelector('.folder-tree-choice[aria-pressed=true]')?.title === 'Photos de famille'",
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.transfer-dialog button')).find(button => button.textContent.trim() === 'Annuler').click()",
  );
  await ready("document.querySelector('.transfer-dialog') === null");
  assert.equal(transfers.length, 0, 'Dropping and cancelling must not move any data');
  await beginDrag('Notes du jour.txt', photoTarget);
  await finishDrag(photoTarget);
  await evaluate("document.querySelector('.transfer-dialog form').requestSubmit()");
  await ready(
    "document.querySelector('.transfer-dialog [role=alert]')?.textContent.includes('déjà ce nom')",
  );
  assert.equal(
    entries.some((entry) => entry.path === 'Notes du jour.txt'),
    true,
    'A destination conflict must leave the source intact',
  );
  assert.deepEqual(transfers.at(-1), {
    endpoint: '/api/v1/move',
    body: {
      from: 'Notes du jour.txt',
      to: 'Photos de famille/Notes du jour.txt',
      overwrite: false,
    },
    etag: '"fixture-3"',
  });
  await evaluate(`(() => {
    const input = document.querySelector('.transfer-dialog input');
    input.value = 'Notes déplacées.txt';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await ready("document.querySelector('.transfer-dialog input').value === 'Notes déplacées.txt'");
  await screenshot('move-dialog.png');
  await evaluate("document.querySelector('.transfer-dialog form').requestSubmit()");
  await ready(
    "document.querySelector('.transfer-dialog') === null && document.querySelectorAll('.file-card').length === 7",
  );
  await evaluate(`(${photoTarget}).querySelector('.file-card-open').click()`);
  await ready("document.querySelectorAll('.file-card').length === 3");
  await beginDrag('Notes déplacées.txt', "document.querySelector('.breadcrumbs button')");
  await finishDrag("document.querySelector('.breadcrumbs button')");
  await ready(
    "document.querySelector('.folder-tree-choice[aria-pressed=true]').title === 'Mes fichiers'",
  );
  await evaluate("document.querySelector('.transfer-dialog form').requestSubmit()");
  await ready(
    "document.querySelector('.transfer-dialog') === null && document.querySelectorAll('.file-card').length === 2",
  );
  await evaluate("document.querySelector('.breadcrumbs button').click()");
  await ready("document.querySelectorAll('.file-card').length === 8");
  const beforePicker = folderRequests.length;
  await fileAction('Documents', 'Copier');
  await ready("document.querySelectorAll('.folder-tree-choice').length === 5");
  assert.equal(
    await evaluate("document.querySelector('.folder-tree-choice[title=Documents]').disabled"),
    true,
    'The source folder must not be a selectable destination',
  );
  assert.deepEqual(
    folderRequests.slice(beforePicker),
    [''],
    'Opening the picker must only list the root, not recursively scan the server',
  );
  await evaluate(
    'document.querySelector(\'.folder-tree-toggle[aria-label="Sous-dossiers de Photos de famille"]\').click()',
  );
  await ready(
    'document.querySelector(\'.folder-tree-choice[title="Photos de famille/Été"]\') !== null',
  );
  assert.deepEqual(folderRequests.slice(beforePicker), ['', 'Photos de famille']);
  await evaluate(
    'document.querySelector(\'.folder-tree-toggle[aria-label="Sous-dossiers de Photos de famille"]\').click()',
  );
  await ready(
    'document.querySelector(\'.folder-tree-choice[title="Photos de famille/Été"]\') === null',
  );
  await evaluate(
    'document.querySelector(\'.folder-tree-toggle[aria-label="Sous-dossiers de Photos de famille"]\').click()',
  );
  await ready(
    'document.querySelector(\'.folder-tree-choice[title="Photos de famille/Été"]\') !== null',
  );
  assert.deepEqual(
    folderRequests.slice(beforePicker),
    ['', 'Photos de famille'],
    'Reopening a branch must reuse its local listing',
  );
  await evaluate(
    'document.querySelector(\'.folder-tree-choice[title="Photos de famille/Été"]\').click()',
  );
  await screenshot('copy-folder-dialog.png');
  await evaluate("document.querySelector('.transfer-dialog form').requestSubmit()");
  await ready("document.querySelector('.transfer-dialog') === null");
  assert.equal(
    entries.some((entry) => entry.path === 'Photos de famille/Été/Documents/Archives'),
    true,
  );
  assert.equal(
    entries.some((entry) => entry.path === 'Documents/Archives'),
    true,
    'Copying a folder must preserve its source',
  );
  await evaluate('document.querySelector(\'[aria-label="Vue liste"]\').click()');
  await ready("document.querySelectorAll('tbody tr').length === 8");
  const rowTarget = `Array.from(document.querySelectorAll('.file-label'))
    .find(button => button.title === 'Photos de famille').closest('tr')`;
  await beginDrag('Notes déplacées.txt', rowTarget);
  await finishDrag(rowTarget);
  await ready(
    "document.querySelector('.folder-tree-choice[aria-pressed=true]')?.title === 'Photos de famille'",
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.transfer-dialog button')).find(button => button.textContent.trim() === 'Annuler').click()",
  );
  await ready("document.querySelector('.transfer-dialog') === null");
  await evaluate('document.querySelector(\'[aria-label="Vue grille"]\').click()');
  await ready("document.querySelectorAll('.file-card').length === 8");
  await evaluate('document.querySelector(\'[aria-label="Passer en mode sombre"]\').click()');
  await ready("document.documentElement.dataset.theme === 'dark'");
  await screenshot('files-dark.png');
  await evaluate("document.querySelector('[role=combobox]').click()");
  await ready("document.querySelector('[role=listbox]') !== null");
  await screenshot('sort-menu-dark.png');
  await evaluate("document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))");
  await ready("document.querySelector('[role=listbox]') === null");
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mon profil')).click()",
  );
  await ready("document.querySelector('.settings-grid') !== null");
  assert.equal(await evaluate('location.pathname'), '/profile');
  assert.equal(await evaluate("document.querySelector('h1').textContent"), 'Mon profil');
  assert.deepEqual(
    await evaluate(
      "Array.from(document.querySelectorAll('.profile-details dd')).map(item => item.textContent)",
    ),
    ['camille', 'Administrateur', '10 Gio'],
  );
  assert.equal(await evaluate("document.querySelector('.profile-account input') === null"), true);
  assert.equal(await evaluate("document.querySelectorAll('.workspace-main h1').length"), 1);
  await reloadPage();
  await ready("document.querySelector('.profile-security .mfa-card') !== null");
  assert.equal(
    await evaluate('location.pathname'),
    '/profile',
    'Reload must preserve the profile page',
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mes fichiers')).click()",
  );
  await ready("document.querySelector('.files-panel') !== null");
  await evaluate("document.querySelector('.account-profile').click()");
  await ready("document.querySelector('.profile-page') !== null");
  assert.equal(await evaluate('location.pathname'), '/profile');
  await evaluate('history.back()');
  await ready("document.querySelector('.files-panel') !== null");
  await evaluate('history.forward()');
  await ready("document.querySelector('.profile-page') !== null");
  await screenshot('profile-dark.png');
  await checkTrashSelection();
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
  await evaluate("document.querySelector('[role=combobox]').click()");
  await ready("document.querySelector('[role=listbox]') !== null");
  assert.equal(
    await evaluate(`(() => {
    const menu = document.querySelector('[role=listbox]').getBoundingClientRect();
    return menu.left >= 0 && menu.right <= innerWidth;
  })()`),
    true,
    'The styled select must fit on mobile',
  );
  await screenshot('sort-menu-mobile.png');
  await evaluate("document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))");
  await ready("document.querySelector('[role=listbox]') === null");
  await fileAction('Documents', 'Déplacer');
  await ready("document.querySelectorAll('.folder-tree-choice').length === 5");
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('move-dialog-mobile.png');
  await evaluate(
    "document.querySelector('.transfer-dialog').dispatchEvent(new Event('cancel', { cancelable: true }))",
  );
  await ready("document.querySelector('.transfer-dialog') === null");
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Mobile page must not overflow horizontally',
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mon profil')).click()",
  );
  await ready("document.querySelector('.settings-grid') !== null");
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Mobile settings must not overflow horizontally',
  );
  await screenshot('profile-mobile.png');
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mes fichiers')).click()",
  );
  await ready("document.querySelectorAll('.file-card').length === 8");
  await evaluate(`(() => {
    window.fixtureUpload = new DataTransfer();
    window.fixtureUpload.items.add(new File(['fixture upload'], 'Depuis mon PC.txt', { type: 'text/plain' }));
    document.querySelector('.files-panel').dispatchEvent(new DragEvent('dragenter', {
      bubbles: true, cancelable: true, dataTransfer: window.fixtureUpload
    }));
  })()`);
  await ready("document.querySelector('.drop-overlay') !== null");
  await evaluate(
    "document.querySelector('.files-panel').dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: window.fixtureUpload }))",
  );
  await ready(
    "document.querySelectorAll('.file-card').length === 9 && document.querySelector('.drop-overlay') === null",
  );
  assert.deepEqual(
    uploads,
    [{ path: 'Depuis mon PC.txt', size: 14, condition: '*' }],
    'Dropping an external file must still upload it without overwriting an existing file',
  );
  await evaluate('document.querySelector(\'[aria-label="Fermer les transferts"]\').click()');
  await ready("document.querySelector('.upload-panel') === null");
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mon profil')).click()",
  );
  await ready("document.querySelector('.mfa-card form input[name=password]') !== null");
  await evaluate(
    `(() => { const form = document.querySelector('.mfa-card form'); form.querySelector('[name=password]').value = 'ui-fixture-password'; form.requestSubmit(); })()`,
  );
  await ready("document.querySelector('.mfa-setup canvas') !== null");
  await ready(
    "document.querySelector('canvas').getContext('2d').getImageData(0, 0, 224, 224).data.some((value, index) => index % 4 === 3 && value > 0)",
  );
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'MFA setup must fit on mobile',
  );
  await screenshot('mfa-setup-mobile.png');
  await evaluate(
    `(() => { const form = document.querySelector('.mfa-setup form'); form.querySelector('[name=code]').value = '123456'; form.requestSubmit(); })()`,
  );
  await ready(
    "document.querySelectorAll('.mfa-codes li').length === 10 && document.querySelector('.main-navigation').textContent.includes('Administration')",
  );
  assert(
    !assetRequests.some((path) => path.includes('admin-page')),
    'Granting admin access must not eagerly fetch its code',
  );
  await screenshot('mfa-recovery-mobile.png');
  await evaluate("document.querySelector('.mfa-card .notice button').click()");
  await ready("document.querySelector('.mfa-codes') === null");
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Administration')).click()",
  );
  await ready("document.querySelectorAll('.admin-account').length === 3");
  assert.equal(await evaluate('location.pathname'), '/admin');
  assert.equal(
    await evaluate(`(() => {
      const links = Array.from(document.querySelectorAll('.main-navigation button'));
      const profile = links.find(button => button.textContent.includes('Mon profil'));
      const admin = links.find(button => button.textContent.includes('Administration'));
      return profile.querySelector('path').getAttribute('d') !== admin.querySelector('path').getAttribute('d');
    })()`),
    true,
    'Profile and administration must have distinct navigation icons',
  );
  assert(
    assetRequests.some((path) => path.includes('admin-page') && /\.(js|tsx)(\?|$)/.test(path)),
  );
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'Admin mobile layout must fit',
  );
  await screenshot('admin-mobile.png');
  await ready("document.querySelectorAll('.admin-usage progress').length === 3");
  assert.deepEqual(
    usageRequests,
    [],
    'cached totals must arrive in the user list without per-user requests',
  );
  assert.equal(
    adminListRequests,
    1,
    'one request must return accounts and their cached measurements',
  );
  assert.equal(
    await evaluate(
      "document.querySelector('.storage-meter .storage-usage-legend').textContent.includes('Corbeille')",
    ),
    true,
  );
  assert.equal(
    await evaluate(
      "document.querySelector('[aria-label=\"Stockage utilisé par alex\"]').style.getPropertyValue('--usage-files-end')",
    ),
    '80%',
  );
  assert.equal(
    await evaluate(
      "document.querySelector('[aria-label=\"Stockage utilisé par alex\"]').getAttribute('aria-valuetext').includes('corbeille')",
    ),
    true,
  );
  assert.equal(
    await evaluate(
      "document.querySelector('.admin-accounts input, .admin-accounts select, .admin-accounts textarea, .admin-accounts [contenteditable=true], .admin-accounts [role=slider]') === null",
    ),
    true,
    'The user list must only show read-only usage bars and action buttons',
  );
  await screenshot('admin-mobile.png');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await ready(
    "document.querySelectorAll('.admin-accounts progress').length === 3 && document.querySelector('dialog') === null",
  );
  await screenshot('admin-utilisation-lecture-seule.png', '.admin-page');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  await evaluate(
    '(() => { const button = document.querySelector(\'[aria-label="Modifier le quota de alex"]\'); button.focus(); button.click(); })()',
  );
  await ready("document.querySelector('.admin-quota-dialog[open]') !== null");
  assert.equal(await evaluate("document.querySelector('.admin-quota-dialog input').value"), '500');
  await screenshot('admin-quota-mobile.png');
  await command('Input.dispatchKeyEvent', {
    type: 'keyDown',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await command('Input.dispatchKeyEvent', {
    type: 'keyUp',
    key: 'Escape',
    code: 'Escape',
    windowsVirtualKeyCode: 27,
  });
  await ready("document.querySelector('.admin-quota-dialog') === null");
  assert.deepEqual(adminUpdates, [], 'Cancelling must not modify the account');
  assert.equal(
    await evaluate("document.activeElement.getAttribute('aria-label')"),
    'Modifier le quota de alex',
  );
  await evaluate('document.querySelector(\'[aria-label="Modifier le quota de alex"]\').click()');
  await evaluate(
    `(() => { const form = document.querySelector('.admin-quota-dialog form'); const input = form.querySelector('[name=quota]'); input.value = '25'; input.dispatchEvent(new Event('input', { bubbles: true })); form.requestSubmit(); })()`,
  );
  assert.deepEqual(
    adminUpdates,
    [],
    'A quota change must wait for explicit second-factor confirmation',
  );
  await enterAdminCode('000000');
  await evaluate("document.querySelector('.admin-quota-dialog form').requestSubmit()");
  await ready("document.querySelector('.admin-quota-dialog [role=alert]') !== null");
  assert.deepEqual(adminUpdates, [], 'An incorrect second factor must not change the quota');
  assert.equal(
    await evaluate("document.querySelector('.admin-quota-dialog [name=quota]').value"),
    '25',
  );
  assert.equal(
    await evaluate("document.querySelector('.admin-quota-dialog [name=admin-code]').value"),
    '',
  );
  await ready("document.activeElement.name === 'admin-code'");
  await screenshot('admin-quota-second-factor-mobile.png', '.admin-quota-dialog');
  await enterAdminCode('123456');
  await evaluate("document.querySelector('.admin-quota-dialog form').requestSubmit()");
  await ready("document.querySelector('.admin-saved') !== null");
  assert.deepEqual(adminUpdates, [{ quota: 26843545600 }]);
  await ready(
    "document.querySelector('.admin-quota-dialog') === null && document.querySelector('.admin-accounts').textContent.includes('Quota dépassé')",
  );
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await screenshot('admin-desktop.png');
  await ready(
    '!document.querySelector(\'[aria-label="Modifier les réglages des aperçus"]\').disabled',
  );
  await evaluate(
    'document.querySelector(\'[aria-label="Modifier les réglages des aperçus"]\').click()',
  );
  await ready("document.querySelector('#preview-settings-title') !== null");
  await evaluate(`(() => {
    const form = document.querySelector('#preview-settings-title').closest('form');
    form.querySelector('[name=images]').value = '25';
    form.querySelector('[name=pdf]').value = '2';
    form.querySelector('[name=text]').value = '0.5';
    form.requestSubmit();
  })()`);
  assert.equal(
    previewSettings.image_auto_bytes,
    0,
    'Preview settings must wait for second-factor confirmation',
  );
  await enterAdminCode('123456');
  await evaluate(
    "document.querySelector('#preview-settings-title').closest('form').requestSubmit()",
  );
  await ready(
    "document.querySelector('#preview-settings-title').closest('dialog').querySelector('[role=alert]') !== null",
  );
  assert.equal(
    previewSettings.image_auto_bytes,
    0,
    'A previous confirmation must not authorize another action',
  );
  await screenshot('admin-preview-second-factor.png', 'dialog[open]:has(#preview-settings-title)');
  await enterAdminCode('654321');
  await evaluate(
    "document.querySelector('#preview-settings-title').closest('form').requestSubmit()",
  );
  await ready(
    "document.querySelector('#preview-settings-title') === null && document.querySelector('.admin-preview-settings').textContent.includes('enregistrés')",
  );
  assert.deepEqual(previewSettings, {
    image_auto_bytes: 26214400,
    pdf_auto_bytes: 2097152,
    text_auto_bytes: 524288,
  });
  await screenshot('admin-preview-settings.png');
  assert.equal(
    await evaluate("document.querySelector('.admin-account').getBoundingClientRect().height < 105"),
    true,
    'Desktop accounts must stay compact',
  );
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  failUsage = true;
  await ready("!document.querySelector('.admin-toolbar button').disabled");
  await evaluate("document.querySelector('.admin-toolbar button').click()");
  await ready(
    "document.querySelector('.admin-page [role=alert]')?.textContent.includes('indisponibles') === true",
  );
  assert.equal(
    await evaluate("document.querySelectorAll('.admin-usage progress').length"),
    3,
    'a refresh error must keep the last measurements visible',
  );
  failUsage = false;
  await ready("!document.querySelector('.admin-toolbar button').disabled");
  await evaluate("document.querySelector('.admin-toolbar button').click()");
  await ready("document.querySelectorAll('.admin-usage progress').length === 3");
  assert.deepEqual(usageRequests, []);
  accountUsage.alex.size_status = 'stale';
  await ready("!document.querySelector('.admin-toolbar button').disabled");
  await evaluate("document.querySelector('.admin-toolbar button').click()");
  await ready(
    "document.querySelector('[aria-label=\"Stockage utilisé par alex\"]').title.includes('Dernière mesure')",
  );
  assert.equal(await evaluate("document.querySelectorAll('.admin-usage progress').length"), 3);
  accountUsage.alex.size_status = 'ready';
  await ready("document.querySelector('[aria-label=\"Stockage utilisé par alex\"]').title === ''");
  await reloadPage();
  await ready("document.querySelectorAll('.admin-account').length === 3");
  entries.push(
    {
      id: 80,
      name: 'Exemple.ts',
      path: 'Exemple.ts',
      is_directory: false,
      size: Buffer.byteLength(codeText),
      modified,
      etag: 'fixture-code',
    },
    {
      id: 81,
      name: 'Souvenir.png',
      path: 'Souvenir.png',
      is_directory: false,
      size: 30 * 1024 * 1024,
      modified,
      etag: 'fixture-image',
    },
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.main-navigation button')).find(button => button.textContent.includes('Mes fichiers')).click()",
  );
  await ready(
    'document.querySelector(\'.file-card-open[title="Exemple.ts"]\') !== null && document.querySelector(\'.file-card-open[title="Souvenir.png"]\') !== null',
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.file-card-open')).find(button => button.title === 'Exemple.ts').click()",
  );
  await ready("document.querySelector('.preview-text .hljs-keyword') !== null");
  assert.equal(
    await evaluate("document.querySelector('.preview-text').textContent.includes('<script>')"),
    true,
  );
  assert.equal(await evaluate('window.fixtureExecuted === undefined'), true);
  await screenshot('code-preview.png');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(
    await evaluate(
      "document.querySelector('.preview-dialog').getBoundingClientRect().width <= innerWidth",
    ),
    true,
  );
  await screenshot('code-preview-mobile.png');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await evaluate("document.querySelector('.preview-header summary').click()");
  await evaluate("document.querySelector('.preview-header .danger-text').click()");
  await ready("document.querySelector('#preview-delete-title') !== null");
  assert.deepEqual(deletions, []);
  await evaluate(
    "document.querySelector('#preview-delete-title').closest('dialog').querySelector('button').click()",
  );
  await ready("document.querySelector('#preview-delete-title') === null");
  await evaluate("document.querySelector('.preview-header summary').click()");
  await evaluate(
    "Array.from(document.querySelectorAll('.preview-header .action-menu button')).find(button => button.textContent.includes('Déplacer')).click()",
  );
  await ready("document.querySelector('.transfer-dialog[open]') !== null");
  assert.equal(await evaluate("document.querySelector('.preview-dialog[open]') !== null"), true);
  await evaluate(
    'document.querySelector(\'.folder-tree-choice[title="Photos de famille"]\').click()',
  );
  await evaluate("document.querySelector('.transfer-dialog form').requestSubmit()");
  await ready(
    "document.querySelector('.preview-dialog') === null && document.querySelector('.transfer-dialog') === null",
  );
  assert(entries.some((entry) => entry.path === 'Photos de famille/Exemple.ts'));
  await ready(
    'document.querySelector(\'.file-card-open[title="Exemple.ts"]\') === null && document.querySelector(\'.file-card-open[title="Souvenir.png"]\') !== null',
  );
  await evaluate(
    "Array.from(document.querySelectorAll('.file-card-open')).find(button => button.title === 'Souvenir.png').click()",
  );
  await ready("document.querySelector('.preview-unavailable button') !== null");
  assert.equal(imageRequests.length, 0, 'an oversized image must not be fetched automatically');
  await screenshot('large-image-preview.png');
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.preview-image')?.naturalWidth > 0");
  assert.equal(imageRequests.length, 1);
  await evaluate("document.querySelector('.preview-header summary').click()");
  await evaluate("document.querySelector('.preview-header .danger-text').click()");
  await ready("document.querySelector('#preview-delete-title') !== null");
  await evaluate(
    "document.querySelector('#preview-delete-title').closest('dialog').querySelector('.primary').click()",
  );
  await ready(
    "document.querySelector('#preview-delete-title') === null && document.querySelector('#preview-title')?.textContent !== 'Souvenir.png'",
  );
  assert.deepEqual(deletions, ['Souvenir.png']);
  await evaluate("document.querySelector('.preview-close').click()");
  entries.push(
    {
      id: 90,
      name: 'Soir tranquille.wav',
      path: 'Soir tranquille.wav',
      is_directory: false,
      size: audioBytes.length,
      modified,
      etag: 'fixture-audio',
    },
    {
      id: 91,
      name: 'Ancien format.mkv',
      path: 'Ancien format.mkv',
      is_directory: false,
      size: 25,
      modified,
      etag: 'fixture-unsupported',
    },
  );
  await reloadPage();
  await ready('document.querySelector(\'.file-card-open[title="Soir tranquille.wav"]\') !== null');
  await evaluate('window.fixtureCsp = []');
  await evaluate(
    'document.querySelector(\'.file-card-open[title="Un dimanche ensemble.mp4"]\').click()',
  );
  await ready("document.querySelector('.preview-unavailable button')?.textContent === 'Lire'");
  assert.equal(
    mediaRequests.length,
    0,
    'opening a media preview must not request its bytes or metadata',
  );
  assert.equal(await evaluate("document.querySelector('video') === null"), true);
  assert(
    !assetRequests.some((path) => path.includes('/media-preview')),
    'media code should load only after explicit playback',
  );
  await screenshot('video-before-playback.png');
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.media-preview video')?.videoWidth === 640");
  await evaluate(
    `(async () => {
    const video = document.querySelector('.media-preview video');
    window.fixtureVideo = video;
    video.muted = true;
    await video.play();
  })()`,
    true,
  );
  await ready('window.fixtureVideo.currentTime > 0');
  assert(
    mediaRequests.some((request) => request.range?.startsWith('bytes=')),
    'native playback should use HTTP ranges',
  );
  assert.equal(
    await evaluate(
      "document.querySelector('video-neutral-skin').shadowRoot.querySelector('media-fullscreen-button') !== null",
    ),
    true,
  );
  await screenshot('video-preview.png', '.preview-dialog');
  await evaluate(
    `window.fixtureVideo.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))`,
  );
  assert.equal(
    await evaluate("document.querySelector('#preview-title').textContent"),
    'Un dimanche ensemble.mp4',
    'player shortcuts must not navigate to another file',
  );
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(
    await evaluate(
      "document.querySelector('.preview-dialog').getBoundingClientRect().width <= innerWidth",
    ),
    true,
  );
  await screenshot('video-preview-mobile.png', '.preview-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await evaluate("document.querySelector('.preview-close').click()");
  await ready(
    "window.fixtureVideo.paused && window.fixtureVideo.getAttribute('src') === null && window.fixtureVideo.readyState === 0",
  );
  await evaluate(
    'document.querySelector(\'.file-card-open[title="Soir tranquille.wav"]\').click()',
  );
  await ready("document.querySelector('.preview-unavailable button')?.textContent === 'Lire'");
  assert(
    !mediaRequests.some((request) => request.path === 'Soir tranquille.wav'),
    'audio must also wait for explicit playback',
  );
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready("document.querySelector('.media-preview audio')?.duration === 20");
  await evaluate(
    `(async () => {
    const audio = document.querySelector('.media-preview audio');
    window.fixtureAudio = audio;
    audio.muted = true;
    await audio.play();
    audio.pause();
    audio.currentTime = 10;
    audio.playbackRate = 1.5;
  })()`,
    true,
  );
  await ready('window.fixtureAudio.currentTime >= 10 && !window.fixtureAudio.seeking');
  await screenshot('audio-preview.png', '.preview-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 390,
    height: 844,
    deviceScaleFactor: 1,
    mobile: true,
  });
  assert.equal(
    await evaluate(
      "document.querySelector('.media-player-host').scrollWidth <= document.querySelector('.media-player-host').clientWidth",
    ),
    true,
  );
  await screenshot('audio-preview-mobile.png', '.preview-dialog');
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await evaluate("document.querySelector('.preview-close').click()");
  await ready(
    "window.fixtureAudio.paused && window.fixtureAudio.getAttribute('src') === null && window.fixtureAudio.readyState === 0",
  );
  await evaluate('document.querySelector(\'.file-card-open[title="Ancien format.mkv"]\').click()');
  await ready("document.querySelector('.preview-unavailable button') !== null");
  await evaluate("document.querySelector('.preview-unavailable button').click()");
  await ready(
    "document.querySelector('.media-preview [role=alert]')?.textContent.includes('codec') === true",
  );
  assert.equal(
    await evaluate("document.querySelector('.preview-footer a[download]') !== null"),
    true,
  );
  assert.deepEqual(
    await evaluate('window.fixtureCsp'),
    [],
    'media playback should work under the production CSP',
  );
  await evaluate("document.querySelector('.preview-close').click()");
  await checkGalleryNavigation();
  await checkAccountLinks();
  await checkPublicShares();
  loggedIn = false;
  await command('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 1000,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await reloadPage();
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
  await evaluate(
    `(() => { const form = document.querySelector('.login-form form'); form.querySelector('[name=username]').value = 'camille'; form.querySelector('[name=password]').value = 'ui-fixture-password'; form.requestSubmit(); })()`,
  );
  await ready("document.querySelector('.mfa-login') !== null");
  assert.equal(
    await evaluate('document.documentElement.scrollWidth <= innerWidth'),
    true,
    'MFA login must fit on mobile',
  );
  await screenshot('mfa-login-mobile.png');
  await evaluate(
    `(() => { const form = document.querySelector('.mfa-login form'); form.querySelector('[name=code]').value = '123456'; form.requestSubmit(); })()`,
  );
  await ready("document.querySelector('.workspace') !== null");
  await ready("document.querySelector('.files-panel') !== null");
  await evaluate(`(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File([new Uint8Array(32 * 1024 * 1024)], 'Gros fichier.bin'));
    document.querySelector('.files-panel').dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: transfer }));
  })()`);
  await ready("document.querySelector('.upload-panel li[data-status=finalizing]') !== null");
  assert.equal(
    await evaluate("document.querySelector('.upload-panel').textContent.includes('Assemblage')"),
    true,
  );
  assert.equal(await evaluate('document.documentElement.scrollWidth <= innerWidth'), true);
  await screenshot('upload-chunked-mobile.png');
  await ready("document.querySelector('.upload-panel li[data-status=done]') !== null");
  assert.equal(chunkUploads.size, 0);
  assert.deepEqual(
    chunkRequests
      .filter((request) => request.method === 'PUT' && request.part === '00001')
      .map((request) => request.size),
    [8 * 1024 * 1024, 4 * 1024 * 1024, 2 * 1024 * 1024],
  );
  assert.equal(
    chunkRequests.filter((request) => request.method === 'PUT' && request.part === '00002').length,
    2,
  );
  assert.equal(chunkRequests.filter((request) => request.method === 'MOVE').length, 1);

  await command('Page.navigate', { url: `${origin}/admin` });
  await ready("document.querySelector('#instance-language-heading') !== null");
  await evaluate(
    'document.querySelector(\'[aria-label="Modifier la langue de l’instance"]\').click()',
  );
  await ready("document.querySelector('dialog[open] [name=default_language]') !== null");
  await evaluate(`(() => {
    const form = document.querySelector('dialog[open] form');
    form.elements.default_language.value = 'fr';
    form.elements['admin-code'].value = '654321';
    form.requestSubmit();
  })()`);
  await ready("document.querySelector('dialog[open]') === null");
  assert.equal(defaultLanguage, 'fr');
  await evaluate(`(() => {
    const selector = document.querySelector('.workspace-header .language-select');
    selector.value = 'en';
    selector.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await ready("document.documentElement.lang === 'en'");
  assert.equal(preferredLanguage, 'en');
  await reloadPage();
  await ready("document.querySelector('#instance-language-heading') !== null");
  assert.equal(await evaluate('document.documentElement.lang'), 'en');
  await evaluate(`(() => {
    const selector = document.querySelector('.workspace-header .language-select');
    selector.value = '';
    selector.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await ready("document.documentElement.lang === 'fr'");
  assert.equal(preferredLanguage, null);
  loggedIn = false;
  await evaluate("localStorage.removeItem('litecloud-language')");
  await command('Page.navigate', { url: origin });
  await ready("document.querySelector('.login-form') !== null");
  assert.equal(await evaluate('document.documentElement.lang'), 'fr');
  assert.deepEqual(exceptions, [], 'No unhandled JavaScript exception during UI checks');
  console.log(`UI checks passed. Fictional-data screenshots: ${output}`);
} catch (error) {
  writeFileSync(join(output, 'browser.log'), stderr);
  await screenshot('failure.png');
  console.error(
    'UI diagnostics:',
    JSON.stringify({
      exceptions,
      state: await evaluate(`({
    dialogs: Array.from(document.querySelectorAll('dialog[open]')).map(dialog => dialog.className),
    source: document.querySelector('.file-drag-handle')?.draggable,
    types: Array.from(window.fixtureDrag?.types ?? []),
    targets: document.querySelectorAll('[data-drop-target=true]').length
  })`),
    }),
  );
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
  await vite?.close();
  const resolved = realpathSync(profile);
  assert(
    resolved.startsWith(realpathSync(cache) + sep),
    'Test profile must remain inside the workspace cache',
  );
  rmSync(resolved, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}
