import { Icon } from './icons';
import { extension, fileIcon, fileKind } from './file-types';
import type { FileEntry } from './api';

export function FileSymbol({ entry, large = false }: { entry: FileEntry; large?: boolean }) {
  const kind = fileKind(entry);
  let label = extension(entry.name).slice(0, 5).toUpperCase();
  if (entry.is_directory) label = '';
  let className = 'file-symbol';
  if (large) className += ' file-symbol-large';
  return (
    <span className={className} data-kind={kind} aria-hidden="true">
      <Icon name={fileIcon(kind)} />
      <span>{label}</span>
    </span>
  );
}
