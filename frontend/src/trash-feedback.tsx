import type { TrashProgress } from './trash-actions';
import type { TrashResult } from './use-trash';

export function TrashFeedback({
  progress,
  result,
}: {
  progress: TrashProgress | null;
  result: TrashResult | null;
}) {
  if (progress !== null) {
    let action = 'Restauration';
    if (progress.action === 'purge') action = 'Suppression définitive';
    return (
      <p className="trash-progress notice" role="status">
        <span className="spinner" />
        {action} : {progress.processed} sur {progress.total}…
      </p>
    );
  }
  if (result === null) return null;
  let success = `${result.succeeded} éléments restaurés.`;
  if (result.succeeded === 0) success = 'Aucune restauration confirmée.';
  if (result.succeeded === 1) success = '1 élément restauré.';
  if (result.action === 'purge') {
    success = `${result.succeeded} éléments supprimés définitivement.`;
    if (result.succeeded === 0) success = 'Aucune suppression confirmée.';
    if (result.succeeded === 1) success = '1 élément supprimé définitivement.';
  }
  if (result.failures.length === 0 && result.unprocessed === 0)
    return (
      <p className="notice" role="status">
        {success}
      </p>
    );
  let remaining = null;
  if (result.unprocessed > 0) {
    let count = `${result.unprocessed} éléments n'ont pas été traités.`;
    if (result.unprocessed === 1) count = "1 élément n'a pas été traité.";
    remaining = <p>Le traitement a été interrompu. {count}</p>;
  }
  return (
    <div className="error trash-result" role="alert">
      <p>{success} Les éléments en échec ou non traités restent sélectionnés.</p>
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
