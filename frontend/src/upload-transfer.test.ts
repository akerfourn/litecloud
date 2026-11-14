import { expect, it, vi } from 'vitest';
import { HttpError } from './api';
import { transferUpload, type UploadProgress } from './upload-transfer';
import type { UploadRequest } from './upload-request';

function fixture(content = 'abcdefghijkl') {
  const controller = new AbortController();
  const events: UploadProgress[] = [];
  const request = vi.fn<(input: UploadRequest) => Promise<void>>().mockResolvedValue(undefined);
  const wait = vi
    .fn<(milliseconds: number, signal: AbortSignal) => Promise<void>>()
    .mockResolvedValue(undefined);
  return {
    controller,
    events,
    request,
    wait,
    input: {
      id: 'fixture-id',
      file: new File([content], 'notes.txt'),
      path: 'Été & souvenirs/notes.txt',
      username: 'alice',
      limits: { max_file_bytes: 100, max_chunks: 10 },
      signal: controller.signal,
      update: (progress: UploadProgress) => events.push(progress),
    },
    dependencies: { request, wait, policy: { threshold: 8, chunkBytes: 4, minimumChunkBytes: 1 } },
  };
}

it('test_upload_should_keep_small_and_empty_files_in_one_conditional_request', async () => {
  for (const content of ['', 'abcdefg']) {
    const f = fixture(content);
    await transferUpload(f.input, f.dependencies);
    expect(f.request).toHaveBeenCalledTimes(1);
    const request = f.request.mock.calls[0]?.[0];
    expect(request?.method).toBe('PUT');
    expect(request?.path).toBe('/api/v1/content?path=%C3%89t%C3%A9%20%26%20souvenirs%2Fnotes.txt');
    expect(request?.headers['If-None-Match']).toBe('*');
    expect(await request?.body?.text()).toBe(content);
  }
});

it('test_chunk_upload_should_preserve_all_bytes_and_finalize_without_overwriting', async () => {
  const f = fixture('abcdefgh');
  const parts: string[] = [];
  f.request.mockImplementation(async (request) => {
    if (request.method === 'PUT') {
      parts.push(await request.body!.text());
      request.progress?.(request.body!.size);
    }
  });

  await transferUpload(f.input, f.dependencies);

  expect(parts).toEqual(['abcd', 'efgh']);
  expect(f.request.mock.calls.map(([request]) => request.method)).toEqual([
    'MKCOL',
    'PUT',
    'PUT',
    'MOVE',
  ]);
  const publication = f.request.mock.calls.at(-1)?.[0];
  expect(publication?.headers).toEqual({
    Destination: '/remote.php/dav/files/alice/%C3%89t%C3%A9%20%26%20souvenirs/notes.txt',
    'OC-Total-Length': '8',
    'If-None-Match': '*',
    Overwrite: 'F',
  });
  expect(f.events.at(-1)).toMatchObject({ progress: 1, status: 'finalizing' });
});

it('test_chunk_retry_should_resend_only_the_failed_fragment_after_an_interrupted_response', async () => {
  const f = fixture();
  let interrupted = false;
  f.request.mockImplementation((request) => {
    if (request.path.endsWith('/00002') && !interrupted) {
      interrupted = true;
      request.progress?.(2);
      throw new HttpError(0, 'Interrupted');
    }
    return Promise.resolve();
  });

  await transferUpload(f.input, f.dependencies);

  expect(
    f.request.mock.calls
      .filter(([request]) => request.method === 'PUT')
      .map(([request]) => request.path.split('/').at(-1)),
  ).toEqual(['00001', '00002', '00002', '00003']);
  expect(f.wait.mock.calls.map(([delay]) => delay)).toEqual([1000]);
  expect(f.events.some((event) => event.message.includes('tentative'))).toBe(true);
});

it('test_proxy_rejection_should_switch_to_chunks_and_reduce_them_without_losing_bytes', async () => {
  const f = fixture('abcdef');
  const parts: string[] = [];
  f.request.mockImplementation(async (request) => {
    if (request.method !== 'PUT') return;
    if (request.path.startsWith('/api/') || request.body!.size > 2)
      throw new HttpError(413, 'Proxy limit');
    parts.push(await request.body!.text());
  });

  await transferUpload(f.input, f.dependencies);

  expect(parts.join('')).toBe('abcdef');
  expect(
    f.request.mock.calls
      .filter(([request]) => request.method === 'PUT')
      .map(([request]) => request.body!.size),
  ).toEqual([6, 4, 2, 2, 2]);
  expect(f.wait).not.toHaveBeenCalled();
});

it('test_failed_chunks_should_stop_after_two_retries_and_delete_staging_only', async () => {
  const f = fixture();
  f.request.mockImplementation((request) => {
    if (request.method === 'PUT') throw new HttpError(503, 'Busy');
    return Promise.resolve();
  });

  await expect(transferUpload(f.input, f.dependencies)).rejects.toMatchObject({ status: 503 });

  expect(f.wait.mock.calls.map(([delay]) => delay)).toEqual([1000, 2000]);
  expect(f.request.mock.calls.map(([request]) => request.method)).toEqual([
    'MKCOL',
    'PUT',
    'PUT',
    'PUT',
    'DELETE',
  ]);
  expect(f.request.mock.calls.at(-1)?.[0].path).toBe(
    '/remote.php/dav/uploads/alice/web-fixture-id',
  );
});

it('test_cancellation_should_interrupt_backoff_and_allow_bounded_staging_cleanup', async () => {
  const f = fixture();
  f.request.mockImplementation((request) => {
    if (request.method === 'PUT') throw new HttpError(0, 'Interrupted');
    return Promise.resolve();
  });
  f.wait.mockImplementation(() => {
    f.controller.abort();
    return Promise.resolve();
  });

  await expect(transferUpload(f.input, f.dependencies)).rejects.toMatchObject({
    name: 'AbortError',
  });

  const cleanup = f.request.mock.calls.at(-1)?.[0];
  expect(cleanup?.method).toBe('DELETE');
  expect(cleanup?.signal.aborted).toBe(false);
  expect(f.request.mock.calls.filter(([request]) => request.method === 'PUT')).toHaveLength(1);
});

it('test_upload_limits_should_reject_oversized_files_before_sending_any_content', async () => {
  const f = fixture();
  f.input.limits.max_file_bytes = 10;

  const transfer = transferUpload(f.input, f.dependencies);
  await expect(transfer).rejects.toMatchObject({ status: 413 });
  await expect(transfer).rejects.toThrow('limite du serveur');
  expect(f.request).not.toHaveBeenCalled();
});

it('test_chunk_count_should_stop_when_proxy_adaptation_would_exceed_server_limits', async () => {
  const f = fixture();
  f.input.limits.max_chunks = 2;

  await expect(transferUpload(f.input, f.dependencies)).rejects.toMatchObject({ status: 413 });
  expect(f.request.mock.calls.map(([request]) => request.method)).toEqual(['MKCOL', 'DELETE']);
});

it('test_quota_and_conflict_errors_should_never_retry_or_publish_another_version', async () => {
  for (const status of [401, 412, 507]) {
    const f = fixture();
    f.request.mockImplementation((request) => {
      if (request.method === 'PUT') throw new HttpError(status, 'Denied');
      return Promise.resolve();
    });
    await expect(transferUpload(f.input, f.dependencies)).rejects.toMatchObject({ status });
    expect(f.request.mock.calls.map(([request]) => request.method)).toEqual([
      'MKCOL',
      'PUT',
      'DELETE',
    ]);
    expect(f.wait).not.toHaveBeenCalled();
  }
});

it('test_lost_publication_response_should_never_repeat_the_final_move', async () => {
  const f = fixture();
  f.request.mockImplementation((request) => {
    if (request.method === 'MOVE') throw new HttpError(0, 'Interrupted');
    return Promise.resolve();
  });

  await expect(transferUpload(f.input, f.dependencies)).rejects.toMatchObject({ status: 0 });
  expect(f.request.mock.calls.filter(([request]) => request.method === 'MOVE')).toHaveLength(1);
  expect(f.wait).not.toHaveBeenCalled();
});
