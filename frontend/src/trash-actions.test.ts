import { describe, expect, it } from 'vitest';
import { HttpError, type TrashEntry } from './api';
import { runTrashBatch, type TrashBatchUpdate } from './trash-actions';

const entries: TrashEntry[] = [
  { id: 'version-a', path: 'Photos/souvenir.jpg', deleted_at: 100 },
  { id: 'version-b', path: 'Photos/souvenir.jpg', deleted_at: 200 },
  { id: 'notes', path: 'notes.txt', deleted_at: 300 },
];

describe('trash batch operations', () => {
  it('should send only one mutation at a time and report each completion', async () => {
    const order: string[] = [];
    const updates: TrashBatchUpdate[] = [];
    let active = 0;
    let maximumActive = 0;
    async function operation(entry: TrashEntry): Promise<void> {
      active += 1;
      maximumActive = Math.max(maximumActive, active);
      order.push(`start:${entry.id}`);
      await Promise.resolve();
      order.push(`end:${entry.id}`);
      active -= 1;
    }

    const result = await runTrashBatch(
      entries,
      operation,
      new AbortController().signal,
      (update) => {
        updates.push(update);
      },
    );

    expect(maximumActive).toBe(1);
    expect(order).toEqual([
      'start:version-a',
      'end:version-a',
      'start:version-b',
      'end:version-b',
      'start:notes',
      'end:notes',
    ]);
    expect(updates.map(({ processed }) => processed)).toEqual([1, 2, 3]);
    expect(result).toEqual({ succeeded: 3, failures: [], unprocessed: 0 });
  });

  it('should preserve the failed version identity and continue after a restore conflict', async () => {
    const completed: string[] = [];
    const updates: TrashBatchUpdate[] = [];
    async function operation(entry: TrashEntry): Promise<void> {
      await Promise.resolve();
      if (entry.id === 'version-a') throw new HttpError(409, 'Un fichier existe déjà.');
      completed.push(entry.id);
    }

    const result = await runTrashBatch(
      entries,
      operation,
      new AbortController().signal,
      (update) => {
        updates.push(update);
      },
    );

    expect(completed).toEqual(['version-b', 'notes']);
    expect(result).toEqual({
      succeeded: 2,
      failures: [{ entry: entries[0], message: 'Un fichier existe déjà.' }],
      unprocessed: 0,
    });
    expect(updates.map(({ entry, succeeded }) => [entry.id, succeeded])).toEqual([
      ['version-a', false],
      ['version-b', true],
      ['notes', true],
    ]);
  });

  it('should stop without retrying on authentication, throttling, server or connection failure', async () => {
    const reasons = [
      new HttpError(401, 'Session expirée.'),
      new HttpError(403, 'Accès refusé.'),
      new HttpError(429, 'Trop de requêtes.'),
      new HttpError(503, 'Serveur indisponible.'),
      new TypeError('Network error'),
    ];
    for (const reason of reasons) {
      const requested: string[] = [];
      async function operation(entry: TrashEntry): Promise<void> {
        requested.push(entry.id);
        await Promise.resolve();
        throw reason;
      }

      const result = await runTrashBatch(
        entries,
        operation,
        new AbortController().signal,
        () => {},
      );

      expect(requested).toEqual(['version-a']);
      expect(result.succeeded).toBe(0);
      expect(result.failures).toHaveLength(1);
      expect(result.failures[0]?.entry.id).toBe('version-a');
      if (reason instanceof HttpError) expect(result.failures[0]?.message).toBe(reason.message);
      else expect(result.failures[0]?.message).toContain('connexion a été interrompue');
      expect(result.unprocessed).toBe(2);
    }
  });

  it('should leave remaining entries untouched when the view is closed during a mutation', async () => {
    const controller = new AbortController();
    const requested: string[] = [];
    async function operation(entry: TrashEntry): Promise<void> {
      requested.push(entry.id);
      await Promise.resolve();
      controller.abort();
    }

    const result = await runTrashBatch(entries, operation, controller.signal, () => {});

    expect(requested).toEqual(['version-a']);
    expect(result).toEqual({ succeeded: 1, failures: [], unprocessed: 2 });
  });
});
