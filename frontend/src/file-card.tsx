import { FileActions, type FileActionsProps } from './file-actions';
import { FileSymbol } from './file-symbol';
import { sizeLabel, sizeTitle } from './folder-sizes';
import { useFolderDrop, type FileDrag } from './use-file-move';
import { FileShareBadge } from './file-share-badge';
import { translate, useLanguage } from './language';

export interface FileItemProps extends FileActionsProps {
  onOpen: (path: string) => void;
  onInspect: (entry: FileActionsProps['entry']) => void;
  drag: FileDrag;
}

export function FileCard({
  entry,
  busy,
  onAction,
  onRemove,
  onOpen,
  onInspect,
  drag,
}: FileItemProps) {
  useLanguage();
  const target = useFolderDrop(entry.path, drag);
  function start(event: DragEvent) {
    drag.start(event, entry);
  }
  function open() {
    if (entry.is_directory) onOpen(entry.path);
    else onInspect(entry);
  }
  let detail = sizeLabel(entry);
  if (entry.is_directory) detail = `${translate('Folder', 'Dossier')} · ${detail}`;
  let dropEvents = {};
  if (entry.is_directory) dropEvents = target.events;
  return (
    <article
      className="file-card"
      data-drop-target={entry.is_directory && target.highlighted}
      {...dropEvents}
    >
      <div className="file-card-actions">
        <FileShareBadge entry={entry} onAction={onAction} />
        <FileActions entry={entry} busy={busy} onAction={onAction} onRemove={onRemove} />
      </div>
      <button
        className="file-card-open"
        onClick={open}
        title={entry.name}
        draggable={!busy}
        onDragStart={start}
        onDragEnd={drag.end}
      >
        <div className="file-card-art">
          <FileSymbol entry={entry} large />
        </div>
        <strong>{entry.name}</strong>
        <span title={sizeTitle(entry)}>{detail}</span>
      </button>
    </article>
  );
}
