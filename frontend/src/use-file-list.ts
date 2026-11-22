import { translate } from './language';
import { useEffect } from 'preact/hooks';
import { api, errorMessage, type FileEntry, type FolderSize } from './api';
import { isSizePending, mergeFolderSizes } from './folder-sizes';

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
    let timer: ReturnType<typeof setTimeout> | undefined;
    let currentFiles: FileEntry[] = [];
    function scheduleSizes(delay: number) {
      if (controller.signal.aborted || !currentFiles.some(isSizePending)) return;
      timer = setTimeout(() => void refreshSizes(delay), delay);
    }
    async function refreshSizes(delay: number) {
      if (document.visibilityState === 'hidden') {
        scheduleSizes(delay);
        return;
      }
      try {
        const sizes = await api<FolderSize[]>(
          `/folder-sizes?path=${encodeURIComponent(directory)}`,
          {
            signal: controller.signal,
          },
        );
        if (controller.signal.aborted) return;
        const updated = mergeFolderSizes(currentFiles, sizes);
        let nextDelay = Math.min(delay * 2, 10000);
        if (updated !== currentFiles) {
          currentFiles = updated;
          setEntries(updated);
          nextDelay = 2000;
        }
        scheduleSizes(nextDelay);
      } catch (error: unknown) {
        if (!controller.signal.aborted) {
          setError(
            translate(
              `Could not refresh folder sizes: ${errorMessage(error)}`,
              `Actualisation des tailles interrompue : ${errorMessage(error)}`,
            ),
          );
        }
      }
    }
    setLoading(true);
    setError('');
    api<FileEntry[]>(`/files?path=${encodeURIComponent(directory)}`, { signal: controller.signal })
      .then((files) => {
        if (!controller.signal.aborted) {
          currentFiles = files;
          setEntries(files);
          scheduleSizes(2000);
        }
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [directory, revision, refresh]);
}
