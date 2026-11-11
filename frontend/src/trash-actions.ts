import { api, errorMessage, HttpError, type TrashEntry } from './api';

export type TrashAction = 'restore' | 'purge';

export interface TrashProgress {
  action: TrashAction;
  processed: number;
  total: number;
}

export interface TrashFailure {
  entry: TrashEntry;
  message: string;
}

export interface TrashBatchResult {
  succeeded: number;
  failures: TrashFailure[];
  unprocessed: number;
}

export interface TrashBatchUpdate {
  entry: TrashEntry;
  succeeded: boolean;
  processed: number;
}

export function applyTrashAction(
  entry: TrashEntry,
  action: TrashAction,
  signal: AbortSignal,
): Promise<void> {
  if (action === 'restore')
    return api('/trash/restore', {
      method: 'POST',
      body: JSON.stringify({ id: entry.id }),
      signal,
    });
  return api(`/trash/${encodeURIComponent(entry.id)}`, { method: 'DELETE', signal });
}

function canContinue(reason: unknown): boolean {
  return (
    reason instanceof HttpError &&
    reason.status >= 400 &&
    reason.status < 500 &&
    ![401, 403, 408, 429].includes(reason.status)
  );
}

export async function runTrashBatch(
  entries: readonly TrashEntry[],
  operation: (entry: TrashEntry) => Promise<void>,
  signal: AbortSignal,
  onSettled: (update: TrashBatchUpdate) => void,
): Promise<TrashBatchResult> {
  const result: TrashBatchResult = { succeeded: 0, failures: [], unprocessed: entries.length };
  for (const entry of entries) {
    if (signal.aborted) break;
    let succeeded = false;
    let interrupted = false;
    try {
      await operation(entry);
      result.succeeded += 1;
      succeeded = true;
    } catch (reason: unknown) {
      if (signal.aborted) break;
      result.failures.push({ entry, message: errorMessage(reason) });
      interrupted = !canContinue(reason);
    }
    result.unprocessed -= 1;
    onSettled({ entry, succeeded, processed: entries.length - result.unprocessed });
    if (interrupted) break;
  }
  return result;
}
