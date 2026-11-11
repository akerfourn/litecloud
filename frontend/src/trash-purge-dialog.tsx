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
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  let title = `Supprimer définitivement ces ${entries.length} éléments ?`;
  if (entries.length === 1) title = 'Supprimer définitivement cet élément ?';
  let more = null;
  if (entries.length === 4) more = <li>Et 1 autre élément.</li>;
  else if (entries.length > 4) more = <li>Et {entries.length - 3} autres éléments.</li>;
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
        Les éléments choisis et tout leur contenu seront supprimés. Cette action est irréversible.
      </p>
      <ul className="trash-purge-paths">
        {entries.slice(0, 3).map((entry) => (
          <li key={entry.id}>{entry.path}</li>
        ))}
        {more}
      </ul>
      <div className="button-row">
        <button onClick={onClose} autoFocus>
          Annuler
        </button>
        <button className="primary" onClick={onConfirm}>
          Supprimer définitivement
        </button>
      </div>
    </dialog>
  );
}
