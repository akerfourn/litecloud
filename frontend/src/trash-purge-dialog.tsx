import { translate, useLanguage } from './language';
import { useEffect, useRef } from 'preact/hooks';
import type { TrashEntry } from './api';
import { Icon } from './icons';

export function TrashPurgeDialog({
  entries,
  onClose,
  onConfirm,
}: {
  entries: readonly TrashEntry[];
  onClose: () => void;
  onConfirm: () => void;
}) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  let title = translate(
    `Permanently delete these ${entries.length} items?`,
    `Supprimer définitivement ces ${entries.length} éléments ?`,
  );
  if (entries.length === 1)
    title = translate('Permanently delete this item?', 'Supprimer définitivement cet élément ?');
  let more = null;
  if (entries.length === 4) more = <li>{translate('And 1 more item.', 'Et 1 autre élément.')}</li>;
  else if (entries.length > 4)
    more = (
      <li>
        {translate('And ', 'Et ')}
        {entries.length - 3}
        {translate(' more items.', ' autres éléments.')}
      </li>
    );
  return (
    <dialog
      className="trash-purge-dialog"
      ref={dialog}
      onCancel={onClose}
      aria-labelledby="trash-purge-title"
      aria-describedby="trash-purge-warning"
    >
      <span className="dialog-emblem">
        <Icon name="trash" />
      </span>
      <h2 id="trash-purge-title">{title}</h2>
      <p className="muted" id="trash-purge-warning">
        {translate(
          'The selected items and all their contents will be permanently deleted.',
          'Les éléments choisis et tout leur contenu seront supprimés. Cette action est irréversible.',
        )}
      </p>
      <ul className="trash-purge-paths">
        {entries.slice(0, 3).map((entry) => (
          <li key={entry.id}>{entry.path}</li>
        ))}
        {more}
      </ul>
      <div className="button-row">
        <button onClick={onClose} autoFocus>
          {translate('Cancel', 'Annuler')}
        </button>
        <button className="primary" onClick={onConfirm}>
          {translate('Delete permanently', 'Supprimer définitivement')}
        </button>
      </div>
    </dialog>
  );
}
