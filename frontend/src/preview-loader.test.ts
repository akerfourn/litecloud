import { afterEach, expect, it, vi } from 'vitest';
import type { FileEntry } from './api';
import { TEXT_PREVIEW_LIMIT } from './file-types';
import { loadPreview } from './preview-loader';

const entry: FileEntry = {
  id: 1,
  name: 'notes.txt',
  path: 'notes.txt',
  size: 5,
  modified: 100,
  is_directory: false,
  etag: 'fixture',
};
afterEach(() => vi.unstubAllGlobals());

it('keeps streaming media out of the buffered image and text loader', async () => {
  const fetcher = vi.fn();
  vi.stubGlobal('fetch', fetcher);
  await expect(
    loadPreview({ ...entry, name: 'film.mp4', path: 'film.mp4' }, new AbortController().signal),
  ).rejects.toMatchObject({ status: 415 });
  expect(fetcher).not.toHaveBeenCalled();
});

it('returns text as text and never interprets markup', async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValue(
      new Response('<script>example</script>', { headers: { etag: '"fixture"' } }),
    );
  vi.stubGlobal('fetch', fetcher);
  const signal = new AbortController().signal;
  expect(await loadPreview(entry, signal)).toEqual({
    kind: 'text',
    text: '<script>example</script>',
  });
  expect(fetcher).toHaveBeenCalledWith('/api/v1/content?path=notes.txt', {
    credentials: 'same-origin',
    signal,
    headers: { 'Accept-Language': 'en', 'If-Match': '"fixture"' },
  });
});

it('refuses a newer version before reading its body', async () => {
  const response = new Response('new bytes', { headers: { etag: '"changed"' } });
  const cancelled = vi.spyOn(response.body!, 'cancel');
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(response));
  await expect(loadPreview(entry, new AbortController().signal)).rejects.toMatchObject({
    status: 412,
  });
  expect(cancelled).toHaveBeenCalledOnce();
});

it('bounds the actual received bytes even when Content-Length is absent', async () => {
  vi.stubGlobal(
    'fetch',
    vi
      .fn()
      .mockResolvedValue(
        new Response(new Uint8Array(TEXT_PREVIEW_LIMIT + 1), { headers: { etag: '"fixture"' } }),
      ),
  );
  await expect(loadPreview(entry, new AbortController().signal)).rejects.toMatchObject({
    status: 413,
  });
});
