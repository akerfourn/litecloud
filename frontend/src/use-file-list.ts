import { useEffect } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';

export function useFileList(
  directory: string,
  revision: number,
  refresh: number,
  setEntries: (entries: FileEntry[]) => void,
  setLoading: (loading: boolean) => void,
  setError: (error: string) => void,
): void {
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    api<FileEntry[]>(`/files?path=${encodeURIComponent(directory)}`, { signal: controller.signal })
      .then((files) => {
        if (!controller.signal.aborted) setEntries(files);
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [directory, revision, refresh]);
}
