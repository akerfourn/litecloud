import { translate, useLanguage } from './language';
import type { TrashProgress } from './trash-actions';
import type { TrashResult } from './use-trash';

export function TrashFeedback({
  progress,
  result,
}: {
  progress: TrashProgress | null;
  result: TrashResult | null;
}) {
  useLanguage();
  if (progress !== null) {
    let action = translate('Restore', 'Restauration');
    if (progress.action === 'purge')
      action = translate('Permanent deletion', 'Suppression définitive');
    return (
      <p className="trash-progress notice" role="status">
        <span className="spinner" />
        {action} : {progress.processed}
        {translate(' of ', ' sur ')}
        {progress.total}…
      </p>
    );
  }
  if (result === null) return null;
  let success = translate(
    `${result.succeeded} items restored.`,
    `${result.succeeded} éléments restaurés.`,
  );
  if (result.succeeded === 0)
    success = translate('No restores confirmed.', 'Aucune restauration confirmée.');
  if (result.succeeded === 1) success = translate('1 item restored.', '1 élément restauré.');
  if (result.action === 'purge') {
    success = translate(
      `${result.succeeded} items permanently deleted.`,
      `${result.succeeded} éléments supprimés définitivement.`,
    );
    if (result.succeeded === 0)
      success = translate('No deletions confirmed.', 'Aucune suppression confirmée.');
    if (result.succeeded === 1)
      success = translate('1 item permanently deleted.', '1 élément supprimé définitivement.');
  }
  if (result.failures.length === 0 && result.unprocessed === 0)
    return (
      <p className="notice" role="status">
        {success}
      </p>
    );
  let remaining = null;
  if (result.unprocessed > 0) {
    let count = translate(
      `${result.unprocessed} items were skipped.`,
      `${result.unprocessed} éléments n'ont pas été traités.`,
    );
    if (result.unprocessed === 1)
      count = translate('1 item was skipped.', "1 élément n'a pas été traité.");
    remaining = (
      <p>
        {translate('The operation was interrupted. ', 'Le traitement a été interrompu. ')}
        {count}
      </p>
    );
  }
  return (
    <div className="error trash-result" role="alert">
      <p>
        {success}
        {translate(
          ' Failed and skipped items remain selected.',
          ' Les éléments en échec ou non traités restent sélectionnés.',
        )}
      </p>
      {remaining}
      <ul>
        {result.failures.map(({ entry, message }) => (
          <li key={entry.id}>
            <strong>{entry.path}</strong> : {message}
          </li>
        ))}
      </ul>
    </div>
  );
}
