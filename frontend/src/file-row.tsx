import { formatSize } from './api';
import { FileActions } from './file-actions';
import type { FileItemProps } from './file-card';
import { FileSymbol } from './file-symbol';

export function FileRow({ entry, busy, onOpen, onInspect, onAction, onRemove }: FileItemProps) {
  function open() {
    if (entry.is_directory) onOpen(entry.path);
    else onInspect(entry);
  }
  let size = formatSize(entry.size);
  if (entry.is_directory) size = '—';
  return (
    <tr>
      <td>
        <button className="file-label" onClick={open} title={entry.name}>
          <FileSymbol entry={entry} />
          <span className="file-name">{entry.name}</span>
        </button>
      </td>
      <td className="file-size">{size}</td>
      <td className="file-date">
        {new Date(entry.modified * 1000).toLocaleDateString('fr-FR', {
          day: 'numeric',
          month: 'short',
          year: 'numeric',
        })}
      </td>
      <td>
        <FileActions entry={entry} busy={busy} onAction={onAction} onRemove={onRemove} />
      </td>
    </tr>
  );
}
