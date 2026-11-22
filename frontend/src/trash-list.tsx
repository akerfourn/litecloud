import { locale, translate, useLanguage } from './language';
import { useEffect, useRef } from 'preact/hooks';
import type { TrashEntry } from './api';
import { Icon } from './icons';

export function TrashSelection({
  total,
  selected,
  busy,
  onToggleAll,
  onRestore,
  onPurge,
}: {
  total: number;
  selected: number;
  busy: boolean;
  onToggleAll: () => void;
  onRestore: () => void;
  onPurge: () => void;
}) {
  useLanguage();
  const checkbox = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (checkbox.current !== null)
      checkbox.current.indeterminate = selected > 0 && selected < total;
  }, [selected, total]);
  let selection = translate('No items selected', 'Aucun élément sélectionné');
  if (selected === 1) selection = translate('1 item selected', '1 élément sélectionné');
  else if (selected > 1)
    selection = translate(`${selected} items selected`, `${selected} éléments sélectionnés`);
  return (
    <div
      className="trash-selection"
      role="group"
      aria-label={translate('Selection actions', 'Actions sur la sélection')}
    >
      <div className="trash-selection-summary">
        <label className="trash-select-all">
          <input
            ref={checkbox}
            type="checkbox"
            checked={total > 0 && selected === total}
            disabled={busy || total === 0}
            onChange={onToggleAll}
          />
          {translate('Select all', 'Tout sélectionner')}
        </label>
        <span className="muted" role="status">
          {selection}
        </span>
      </div>
      <div className="button-row">
        <button onClick={onRestore} disabled={busy || selected === 0}>
          <Icon name="restore" />
          {translate('Restore', 'Restaurer')}
        </button>
        <button className="danger-text" onClick={onPurge} disabled={busy || selected === 0}>
          <Icon name="trash" />
          {translate('Delete permanently', 'Supprimer définitivement')}
        </button>
      </div>
    </div>
  );
}

export function TrashList({
  entries,
  selected,
  busy,
  onToggle,
  onRestore,
  onPurge,
}: {
  entries: readonly TrashEntry[];
  selected: ReadonlySet<string>;
  busy: boolean;
  onToggle: (id: string) => void;
  onRestore: (entry: TrashEntry) => void;
  onPurge: (entry: TrashEntry) => void;
}) {
  useLanguage();
  return (
    <ul
      className="trash-list"
      aria-label={translate('Trash items', 'Éléments de la corbeille')}
      aria-busy={busy}
    >
      {entries.map((entry) => (
        <TrashRow
          key={entry.id}
          entry={entry}
          selected={selected.has(entry.id)}
          busy={busy}
          onToggle={onToggle}
          onRestore={onRestore}
          onPurge={onPurge}
        />
      ))}
    </ul>
  );
}

function TrashRow({
  entry,
  selected,
  busy,
  onToggle,
  onRestore,
  onPurge,
}: {
  entry: TrashEntry;
  selected: boolean;
  busy: boolean;
  onToggle: (id: string) => void;
  onRestore: (entry: TrashEntry) => void;
  onPurge: (entry: TrashEntry) => void;
}) {
  useLanguage();
  function toggle() {
    onToggle(entry.id);
  }
  function restore() {
    onRestore(entry);
  }
  function purge() {
    onPurge(entry);
  }
  const deletedAt = new Date(entry.deleted_at * 1000).toLocaleString(locale());
  return (
    <li data-selected={selected}>
      <input
        type="checkbox"
        checked={selected}
        disabled={busy}
        onChange={toggle}
        aria-label={translate(
          `Select ${entry.path}, deleted on ${deletedAt}`,
          `Sélectionner ${entry.path}, supprimé le ${deletedAt}`,
        )}
      />
      <div className="trash-entry">
        <strong>{entry.path}</strong>
        <span className="muted">{deletedAt}</span>
      </div>
      <div className="button-row">
        <button onClick={restore} disabled={busy} aria-label={`Restaurer ${entry.path}`}>
          {translate('Restore', 'Restaurer')}
        </button>
        <button
          className="danger-text"
          onClick={purge}
          disabled={busy}
          aria-label={translate(
            `Permanently delete ${entry.path}`,
            `Supprimer définitivement ${entry.path}`,
          )}
        >
          {translate('Delete permanently', 'Supprimer définitivement')}
        </button>
      </div>
    </li>
  );
}
