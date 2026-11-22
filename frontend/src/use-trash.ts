import { translate } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, type TrashEntry } from './api';
import {
  applyTrashAction,
  runTrashBatch,
  type TrashAction,
  type TrashBatchResult,
  type TrashProgress,
} from './trash-actions';

export interface TrashResult extends TrashBatchResult {
  action: TrashAction;
}

interface TrashState {
  entries: TrashEntry[];
  selected: ReadonlySet<string>;
  selectedEntries: TrashEntry[];
  loading: boolean;
  error: string;
  progress: TrashProgress | null;
  result: TrashResult | null;
  toggle: (id: string) => void;
  toggleAll: () => void;
  execute: (action: TrashAction, entries: readonly TrashEntry[]) => Promise<void>;
}

export function useTrash(onChanged: () => void): TrashState {
  const [entries, setEntries] = useState<TrashEntry[]>([]);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [progress, setProgress] = useState<TrashProgress | null>(null);
  const [result, setResult] = useState<TrashResult | null>(null);
  const lifecycle = useRef<AbortController | null>(null);
  const running = useRef(false);

  useEffect(() => {
    const controller = new AbortController();
    lifecycle.current = controller;
    void api<TrashEntry[]>('/trash', { signal: controller.signal })
      .then((entries) => {
        if (!controller.signal.aborted) setEntries(entries);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, []);

  function toggle(id: string) {
    if (running.current || loading) return;
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleAll() {
    if (running.current || loading) return;
    setSelected((current) => {
      if (entries.every((entry) => current.has(entry.id))) return new Set();
      return new Set(entries.map((entry) => entry.id));
    });
  }

  async function refresh(signal: AbortSignal): Promise<void> {
    try {
      const current = await api<TrashEntry[]>('/trash', { signal });
      if (signal.aborted) return;
      const ids = new Set(current.map((entry) => entry.id));
      setEntries(current);
      setSelected((selection) => new Set([...selection].filter((id) => ids.has(id))));
    } catch (reason: unknown) {
      if (!signal.aborted)
        setError(
          translate(
            `Could not refresh the trash: ${errorMessage(reason)}`,
            `Impossible d'actualiser la corbeille : ${errorMessage(reason)}`,
          ),
        );
    }
  }

  async function execute(action: TrashAction, targets: readonly TrashEntry[]): Promise<void> {
    const controller = lifecycle.current;
    if (running.current || targets.length === 0 || controller === null || controller.signal.aborted)
      return;
    const signal = controller.signal;
    running.current = true;
    setError('');
    setResult(null);
    setSelected((current) => new Set([...current, ...targets.map((entry) => entry.id)]));
    setProgress({ action, processed: 0, total: targets.length });
    try {
      const outcome = await runTrashBatch(
        targets,
        (entry) => applyTrashAction(entry, action, signal),
        signal,
        ({ entry, succeeded, processed }) => {
          if (signal.aborted) return;
          if (succeeded) {
            setEntries((current) => current.filter((item) => item.id !== entry.id));
            setSelected((current) => {
              const next = new Set(current);
              next.delete(entry.id);
              return next;
            });
          }
          setProgress({ action, processed, total: targets.length });
        },
      );
      if (signal.aborted) return;
      setResult({ ...outcome, action });
      await refresh(signal);
    } finally {
      running.current = false;
      if (!signal.aborted) setProgress(null);
      onChanged();
    }
  }

  const selectedEntries = entries.filter((entry) => selected.has(entry.id));
  return {
    entries,
    selected,
    selectedEntries,
    loading,
    error,
    progress,
    result,
    toggle,
    toggleAll,
    execute,
  };
}
