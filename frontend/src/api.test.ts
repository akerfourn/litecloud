import { afterEach, describe, expect, it, vi } from 'vitest';
import { fetchServerInfo } from './api';

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('fetchServerInfo', () => {
  it('should return server information when the API payload is valid', async () => {
    const info = { name: 'LiteCloud', version: '0.1.0' };
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json(info)));

    const result = await fetchServerInfo(new AbortController().signal);

    expect(result).toEqual(info);
  });

  it('should reject the response when the server returns an HTTP error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status: 503 })));

    await expect(fetchServerInfo(new AbortController().signal)).rejects.toThrow(
      'Le serveur a retourné une erreur HTTP 503.',
    );
  });

  it('should reject the payload when the server version is missing', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(Response.json({ name: 'LiteCloud' })));

    await expect(fetchServerInfo(new AbortController().signal)).rejects.toThrow(
      'La réponse du serveur est invalide.',
    );
  });

  it('should propagate network errors when the server is unreachable', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('Failed to fetch')));

    const result = fetchServerInfo(new AbortController().signal);

    await expect(result).rejects.toThrow(TypeError);
    await expect(result).rejects.toThrow('Failed to fetch');
  });
});
