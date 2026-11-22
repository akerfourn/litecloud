import { translate, useLanguage } from './language';
import { useState } from 'preact/hooks';
import type { TrashEntry } from './api';
import { Icon } from './icons';
import { TrashFeedback } from './trash-feedback';
import { TrashList, TrashSelection } from './trash-list';
import { TrashPurgeDialog } from './trash-purge-dialog';
import { useTrash } from './use-trash';

export function Trash({ onChanged }: { onChanged: () => void }) {
  useLanguage();
  const trash = useTrash(onChanged);
  const [purgeTargets, setPurgeTargets] = useState<readonly TrashEntry[] | null>(null);
  const busy = trash.progress !== null;

  function restore(entry: TrashEntry) {
    void trash.execute('restore', [entry]);
  }
  function purge(entry: TrashEntry) {
    setPurgeTargets([entry]);
  }
  function restoreSelected() {
    void trash.execute('restore', trash.selectedEntries);
  }
  function purgeSelected() {
    setPurgeTargets(trash.selectedEntries);
  }
  function closePurge() {
    setPurgeTargets(null);
  }
  function confirmPurge() {
    if (purgeTargets === null) return;
    void trash.execute('purge', purgeTargets);
    closePurge();
  }

  let errorContent = null;
  if (trash.error !== '')
    errorContent = (
      <p className="error" role="alert">
        {trash.error}
      </p>
    );
  let content = (
    <div className="empty-state">
      <span className="empty-art">
        <Icon name="trash" />
      </span>
      <h2>{translate('The trash is empty.', 'Rien à récupérer pour le moment.')}</h2>
      <p>
        {translate(
          'Deleted files will appear here.',
          'Les fichiers supprimés vous attendront ici.',
        )}
      </p>
    </div>
  );
  if (trash.loading)
    content = (
      <div className="empty-state" role="status">
        <span className="spinner" />
        <p>{translate('Opening trash…', 'Ouverture de la corbeille…')}</p>
      </div>
    );
  else if (trash.error !== '' && trash.entries.length === 0) content = <></>;
  else if (trash.entries.length > 0 || busy)
    content = (
      <>
        <TrashSelection
          total={trash.entries.length}
          selected={trash.selectedEntries.length}
          busy={busy}
          onToggleAll={trash.toggleAll}
          onRestore={restoreSelected}
          onPurge={purgeSelected}
        />
        <TrashList
          entries={trash.entries}
          selected={trash.selected}
          busy={busy}
          onToggle={trash.toggle}
          onRestore={restore}
          onPurge={purge}
        />
      </>
    );
  let confirmation = null;
  if (purgeTargets !== null)
    confirmation = (
      <TrashPurgeDialog entries={purgeTargets} onClose={closePurge} onConfirm={confirmPurge} />
    );
  return (
    <section className="trash-panel">
      <div className="page-heading">
        <div>
          <p className="eyebrow">{translate('Recover files', 'Récupérer un fichier')}</p>
          <h1>{translate('Trash', 'Corbeille')}</h1>
        </div>
      </div>
      <p className="muted">
        {translate(
          'Deleted files and replaced versions count against your quota. Restoring an item requires a free destination.',
          "Les fichiers supprimés et les anciennes versions remplacées restent ici. Ils comptent dans votre quota. Une restauration n'écrase jamais un fichier existant.",
        )}
      </p>
      {errorContent}
      <TrashFeedback progress={trash.progress} result={trash.result} />
      {content}
      {confirmation}
    </section>
  );
}
