import type { FileEntry } from './api';

export interface FileNameAction {
  kind: 'folder' | 'rename';
  entry: FileEntry | null;
}

export interface FileTransferAction {
  kind: 'move' | 'copy';
  entry: FileEntry;
  destination?: string;
}

export interface FileShareAction {
  kind: 'share';
  entry: FileEntry;
}

export type FileAction = FileNameAction | FileTransferAction | FileShareAction;
