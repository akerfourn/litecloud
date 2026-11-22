import { translate } from './language';
import { formatSize, type FileEntry, type FolderSize } from './api';

export function isSizePending(entry: FileEntry): boolean {
  return entry.is_directory && entry.size_status !== 'ready';
}

export function hasSize(entry: FileEntry): boolean {
  return !entry.is_directory || entry.size_status === 'ready' || entry.size_status === 'stale';
}

export function sizeLabel(entry: FileEntry): string {
  if (!hasSize(entry)) {
    return translate('Calculating…', 'Calcul en cours…');
  }
  if (entry.size_status === 'stale') return `≈ ${formatSize(entry.size)}`;
  return formatSize(entry.size);
}

export function sizeTitle(entry: FileEntry): string | undefined {
  if (!isSizePending(entry)) return undefined;
  if (entry.size_status === 'stale')
    return translate(
      'Last calculated size, updating in the background.',
      'Dernière taille calculée ; mise à jour en cours.',
    );
  return translate(
    'The folder size is calculated in the background.',
    'La taille de ce dossier est calculée progressivement en arrière-plan.',
  );
}

export function mergeFolderSizes(entries: FileEntry[], sizes: FolderSize[]): FileEntry[] {
  const byPath = new Map(sizes.map((size) => [size.path, size]));
  let changed = false;
  const updated = entries.map((entry) => {
    const cached = byPath.get(entry.path);
    if (!entry.is_directory || cached === undefined) return entry;
    const etag = cached.etag ?? entry.etag;
    if (
      entry.size === cached.size &&
      entry.size_status === cached.size_status &&
      entry.etag === etag
    ) {
      return entry;
    }
    changed = true;
    return { ...entry, size: cached.size, size_status: cached.size_status, etag };
  });
  if (!changed) return entries;
  return updated;
}
