import { afterEach, describe, expect, it, vi } from 'vitest';
import { api, fetchServerInfo } from './api';

afterEach(() => {
  vi.unstubAllGlobals();
});

it('accepts successful empty creation responses for folders and copies', async () => {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status: 201 })));
  await expect(api('/directories', { method: 'POST', body: '{}' })).resolves.toBeUndefined();
});

it('preserves the HTTP status when a reverse proxy returns a non-JSON error', async () => {
  vi.stubGlobal(
    'fetch',
    vi.fn().mockResolvedValue(new Response('<h1>Unavailable</h1>', { status: 503 })),
  );
  await expect(api('/files')).rejects.toMatchObject({ status: 503 });
});

describe('fetchServerInfo', () => {
  it('should return server information when the API payload is valid', async () => {
    const info = { name: 'LiteCloud', version: '0.1.0', default_language: 'fr' };
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json(info)));

    const result = await fetchServerInfo(new AbortController().signal);

    expect(result).toEqual(info);
  });

  it('should reject the response when the server returns an HTTP error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status: 503 })));

    await expect(fetchServerInfo(new AbortController().signal)).rejects.toThrow(
      'The server returned HTTP 503.',
    );
  });

  it('should reject the payload when the server version is missing', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({ name: 'LiteCloud' })));

    await expect(fetchServerInfo(new AbortController().signal)).rejects.toThrow(
      'Invalid server response.',
    );
  });

  it('should propagate network errors when the server is unreachable', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('Failed to fetch')));

    const result = fetchServerInfo(new AbortController().signal);

    await expect(result).rejects.toThrow(TypeError);
    await expect(result).rejects.toThrow('Failed to fetch');
  });
});
