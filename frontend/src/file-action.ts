import type { FileEntry } from './api';

export interface FileAction {
  kind: 'folder' | 'rename' | 'move' | 'copy';
  entry: FileEntry | null;
}
