import { describe, expect, it } from 'vitest';
import type { FileEntry } from './api';
import { isInsideSource, parentPath, transferError } from './file-transfer';

const folder: FileEntry = {
  id: 1,
  name: 'Photos',
  path: 'Documents/Photos',
  is_directory: true,
  size: 0,
  modified: 100,
  etag: 'fixture',
};

describe('file transfer destinations', () => {
  it('rejects a folder and its descendants without confusing sibling prefixes', () => {
    expect(isInsideSource(folder, 'Documents/Photos')).toBe(true);
    expect(isInsideSource(folder, 'Documents/Photos/Été')).toBe(true);
    expect(isInsideSource(folder, 'Documents/Photos anciennes')).toBe(false);
    expect(transferError(folder, 'Documents/Photos/Été', 'Copie')).toContain('inside itself');
    expect(transferError(folder, 'Documents/Photos anciennes', 'Photos')).toBe('');
  });
  it('allows moving to the root and renaming a copy in the current directory', () => {
    expect(transferError(folder, '', folder.name)).toBe('');
    expect(transferError(folder, 'Documents', folder.name)).toContain('different folder');
    expect(transferError(folder, 'Documents', 'Photos sauvegardées')).toBe('');
    expect(parentPath(folder.path)).toBe('Documents');
    expect(parentPath('Photos')).toBe('');
  });
  it('rejects names that would change the chosen directory or contain control characters', () => {
    for (const name of ['', '.', '..', '../Photos', 'été/photos', 'a\0b', 'a\nb'])
      expect(transferError(folder, '', name)).toContain('name without folder separators');
    expect(transferError(folder, '', 'Été & souvenirs.jpg')).toBe('');
  });
  it('leaves platform-specific printable filename restrictions to the server', () => {
    for (const name of ['key_*.png', '12:30.jpg', 'a?b|c<d>".txt', 'a\\b', 'CON', 'name.'])
      expect(transferError(folder, '', name)).toBe('');
  });
});
