import { useEffect, useRef, useState } from 'preact/hooks';
import { errorMessage, joinPath, responseError, HttpError } from './api';

export interface UploadJob {
  id: string;
  file: File;
  path: string;
  progress: number;
  status: 'waiting' | 'uploading' | 'done' | 'error' | 'cancelled';
  message: string;
}

function upload(
  job: UploadJob,
  signal: AbortSignal,
  onProgress: (value: number) => void,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open('PUT', `/api/v1/content?path=${encodeURIComponent(job.path)}`);
    request.setRequestHeader('X-LiteCloud-Request', '1');
    request.setRequestHeader('If-None-Match', '*');
    request.timeout = 3600000;
    function abort() {
      request.abort();
    }
    function finish() {
      signal.removeEventListener('abort', abort);
    }
    request.upload.onprogress = (event) => {
      if (event.lengthComputable) onProgress(event.loaded / event.total);
    };
    request.onload = () => {
      finish();
      if (request.status >= 200 && request.status < 300) {
        resolve();
        return;
      }
      if (request.status === 401) window.dispatchEvent(new Event('litecloud-session-expired'));
      let payload: unknown;
      try {
        payload = JSON.parse(request.responseText) as unknown;
      } catch {
        payload = null;
      }
      reject(new HttpError(request.status, responseError(payload, request.status)));
    };
    request.onerror = () => {
      finish();
      reject(new Error('Network error'));
    };
    request.ontimeout = () => {
      finish();
      reject(new Error('Timeout'));
    };
    request.onabort = () => {
      finish();
      reject(new DOMException('Cancelled', 'AbortError'));
    };
    signal.addEventListener('abort', abort, { once: true });
    if (signal.aborted) {
      finish();
      reject(new DOMException('Cancelled', 'AbortError'));
      return;
    }
    request.send(job.file);
  });
}

export function useUploads(onSettled: () => void) {
  const [jobs, setJobs] = useState<UploadJob[]>([]);
  const [busy, setBusy] = useState(false);
  const pending = useRef<UploadJob[]>([]);
  const active = useRef<AbortController | null>(null);
  const running = useRef(false);
  const alive = useRef(true);
  const settled = useRef(onSettled);
  settled.current = onSettled;

  useEffect(
    () => () => {
      alive.current = false;
      pending.current = [];
      active.current?.abort();
    },
    [],
  );

  function update(id: string, change: Partial<UploadJob>) {
    if (alive.current)
      setJobs((previous) =>
        previous.map((job) => {
          if (job.id === id) return { ...job, ...change };
          return job;
        }),
      );
  }

  async function pump() {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    while (pending.current.length > 0 && alive.current) {
      const job = pending.current.shift();
      if (job === undefined) break;
      const controller = new AbortController();
      active.current = controller;
      update(job.id, { status: 'uploading' });
      try {
        await upload(job, controller.signal, (progress) => update(job.id, { progress }));
        update(job.id, { status: 'done', progress: 1 });
      } catch (error: unknown) {
        let status: UploadJob['status'] = 'error';
        if (controller.signal.aborted) status = 'cancelled';
        update(job.id, { status, message: errorMessage(error) });
        if (error instanceof HttpError && error.status === 401) pending.current = [];
      }
    }
    active.current = null;
    running.current = false;
    if (alive.current) {
      setBusy(false);
      settled.current();
    }
  }

  function enqueue(files: FileList | File[], parent: string) {
    const additions = Array.from(files).map((file): UploadJob => ({
      id: crypto.randomUUID(),
      file,
      path: joinPath(parent, file.name),
      progress: 0,
      status: 'waiting',
      message: '',
    }));
    pending.current.push(...additions);
    setJobs((previous) => [
      ...previous.filter((job) => job.status === 'waiting' || job.status === 'uploading'),
      ...additions,
    ]);
    void pump();
  }

  function cancel() {
    pending.current = [];
    active.current?.abort();
    setJobs((previous) =>
      previous.map((job) => {
        if (job.status === 'waiting') return { ...job, status: 'cancelled', message: 'Annulé.' };
        return job;
      }),
    );
  }

  function dismiss() {
    if (!running.current) setJobs([]);
  }
  return { jobs, busy, enqueue, cancel, dismiss };
}
