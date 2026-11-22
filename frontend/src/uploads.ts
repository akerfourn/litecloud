import { translate } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, joinPath, HttpError } from './api';
import { transferUpload, type UploadLimits } from './upload-transfer';

export interface UploadJob {
  id: string;
  file: File;
  path: string;
  progress: number;
  status: 'waiting' | 'uploading' | 'finalizing' | 'done' | 'error' | 'cancelled';
  message: string;
}

export function useUploads(username: string, onSettled: () => void) {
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
    let limits: UploadLimits | null = null;
    while (pending.current.length > 0 && alive.current) {
      const job = pending.current.shift();
      if (job === undefined) break;
      const controller = new AbortController();
      active.current = controller;
      update(job.id, { status: 'uploading' });
      let finalizing = false;
      try {
        if (limits === null)
          limits = await api<UploadLimits>('/upload-limits', { signal: controller.signal });
        await transferUpload({
          ...job,
          username,
          limits,
          signal: controller.signal,
          update: (progress) => {
            finalizing = progress.status === 'finalizing';
            update(job.id, progress);
          },
        });
        update(job.id, { status: 'done', progress: 1, message: '' });
      } catch (error: unknown) {
        let status: UploadJob['status'] = 'error';
        if (controller.signal.aborted) status = 'cancelled';
        let message = errorMessage(error);
        if (controller.signal.aborted && finalizing)
          message = translate(
            'Cancellation was requested during finalization. Check the folder.',
            'Annulation demandée pendant la finalisation. Vérifiez le dossier.',
          );
        update(job.id, { status, message });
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
      ...previous.filter(
        (job) =>
          job.status === 'waiting' || job.status === 'uploading' || job.status === 'finalizing',
      ),
      ...additions,
    ]);
    void pump();
  }

  function cancel() {
    pending.current = [];
    active.current?.abort();
    setJobs((previous) =>
      previous.map((job) => {
        if (job.status === 'waiting')
          return { ...job, status: 'cancelled', message: translate('Cancelled.', 'Annulé.') };
        return job;
      }),
    );
  }

  function dismiss() {
    if (!running.current) setJobs([]);
  }
  return { jobs, busy, enqueue, cancel, dismiss };
}
