import { locale, translate, useLanguage } from './language';
import { FileActions } from './file-actions';
import type { FileItemProps } from './file-card';
import { FileSymbol } from './file-symbol';
import { Icon } from './icons';
import { sizeLabel, sizeTitle } from './folder-sizes';
import { useFolderDrop } from './use-file-move';
import { FileShareBadge } from './file-share-badge';

export function FileRow({
  entry,
  busy,
  onOpen,
  onInspect,
  onAction,
  onRemove,
  drag,
}: FileItemProps) {
  useLanguage();
  const target = useFolderDrop(entry.path, drag);
  function start(event: DragEvent) {
    drag.start(event, entry);
    if (event.defaultPrevented || event.dataTransfer === null) return;
    if (event.currentTarget instanceof HTMLElement) {
      const row = event.currentTarget.closest('.file-row');
      if (row instanceof HTMLElement) {
        event.dataTransfer.setDragImage(row, 30, row.offsetHeight / 2);
      }
    }
  }
  function move() {
    onAction({ kind: 'move', entry });
  }
  function open() {
    if (entry.is_directory) onOpen(entry.path);
    else onInspect(entry);
  }
  const size = sizeLabel(entry);
  let dropEvents = {};
  if (entry.is_directory) dropEvents = target.events;
  return (
    <tr
      className="file-row"
      data-drop-target={entry.is_directory && target.highlighted}
      {...dropEvents}
    >
      <td>
        <div className="file-row-name">
          <button
            type="button"
            className="file-drag-handle"
            draggable={!busy}
            disabled={busy}
            onDragStart={start}
            onDragEnd={drag.end}
            onClick={move}
            aria-label={translate(`Move ${entry.name}`, `Déplacer ${entry.name}`)}
            title={translate(
              'Drag to move, or click to choose a folder',
              'Glisser pour déplacer, ou cliquer pour choisir un dossier',
            )}
          >
            <Icon name="grip" />
          </button>
          <button className="file-label" onClick={open} title={entry.name}>
            <FileSymbol entry={entry} />
            <span className="file-name">{entry.name}</span>
          </button>
          <FileShareBadge entry={entry} onAction={onAction} />
        </div>
      </td>
      <td className="file-size" title={sizeTitle(entry)}>
        {size}
      </td>
      <td className="file-date">
        {new Date(entry.modified * 1000).toLocaleDateString(locale(), {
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
