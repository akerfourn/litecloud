import { formatSize } from './api';
import { FileActions, type FileActionsProps } from './file-actions';
import { FileSymbol } from './file-symbol';

export interface FileItemProps extends FileActionsProps {
  onOpen: (path: string) => void;
  onInspect: (entry: FileActionsProps['entry']) => void;
}

export function FileCard({ entry, busy, onAction, onRemove, onOpen, onInspect }: FileItemProps) {
  function open() {
    if (entry.is_directory) onOpen(entry.path);
    else onInspect(entry);
  }
  let detail = formatSize(entry.size);
  if (entry.is_directory) detail = 'Dossier';
  return (
    <article className="file-card">
      <div className="file-card-actions">
        <FileActions entry={entry} busy={busy} onAction={onAction} onRemove={onRemove} />
      </div>
      <button className="file-card-open" onClick={open} title={entry.name}>
        <div className="file-card-art">
          <FileSymbol entry={entry} large />
        </div>
        <strong>{entry.name}</strong>
        <span>{detail}</span>
      </button>
    </article>
  );
}
