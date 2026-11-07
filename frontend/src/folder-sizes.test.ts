import { describe, expect, it } from 'vitest';
import type { FileEntry, FolderSize } from './api';
import { isSizePending, mergeFolderSizes, sizeLabel } from './folder-sizes';

function folder(properties: Partial<FileEntry> = {}): FileEntry {
  return {
    id: 1,
    name: 'Documents',
    path: 'Documents',
    is_directory: true,
    size: 0,
    size_status: 'pending',
    modified: 100,
    etag: 'initial',
    ...properties,
  };
}

describe('folder size display', () => {
  it('distinguishes an empty folder, an unknown size and a stale total', () => {
    expect(sizeLabel(folder())).toBe('Calcul en cours…');
    expect(sizeLabel(folder({ size_status: 'ready' }))).toBe('0 o');
    expect(sizeLabel(folder({ size: 1024, size_status: 'stale' }))).toBe('≈ 1 Kio');
    expect(isSizePending(folder({ size_status: 'ready' }))).toBe(false);
    expect(isSizePending(folder({ size_status: 'stale' }))).toBe(true);
  });

  it('refreshes folder totals and etags while preserving files and unrelated entries', () => {
    const file = folder({ path: 'notes.txt', is_directory: false, size: 3 });
    const entries = [folder(), file];
    const sizes: FolderSize[] = [
      { path: 'Documents', size: 1024, size_status: 'ready', etag: 'calculated' },
      { path: 'notes.txt', size: 999, size_status: 'ready', etag: 'ignored' },
      { path: 'Elsewhere', size: 999, size_status: 'ready', etag: null },
    ];

    const updated = mergeFolderSizes(entries, sizes);

    expect(updated[0]).toMatchObject({ size: 1024, size_status: 'ready', etag: 'calculated' });
    expect(updated[1]).toBe(file);
    expect(entries[0]?.size_status).toBe('pending');
    expect(mergeFolderSizes(updated, sizes)).toBe(updated);
  });
});
