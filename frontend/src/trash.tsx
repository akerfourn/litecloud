import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, post, type TrashEntry } from './api';
import { Icon } from './icons';

export function Trash({ onChanged }: { onChanged: () => void }) {
  const [entries, setEntries] = useState<TrashEntry[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    void api<TrashEntry[]>('/trash', { signal: controller.signal })
      .then(setEntries)
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [revision]);
  async function restore(id: string) {
    setBusy(true);
    setError('');
    try {
      await post('/trash/restore', { id });
      setRevision((value) => value + 1);
      onChanged();
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  async function purge(id: string) {
    if (
      !window.confirm(
        'Supprimer définitivement cette entrée et tout son contenu ? Cette action est irréversible.',
      )
    )
      return;
    setBusy(true);
    setError('');
    try {
      await api(`/trash/${encodeURIComponent(id)}`, { method: 'DELETE' });
      setRevision((value) => value + 1);
      onChanged();
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let content = (
    <div className="empty-state">
      <span className="empty-art">
        <Icon name="trash" />
      </span>
      <h2>Rien à récupérer pour le moment.</h2>
      <p>Les fichiers supprimés vous attendront ici.</p>
    </div>
  );
  if (loading)
    content = (
      <div className="empty-state" role="status">
        <span className="spinner" />
        <p>Ouverture de la corbeille…</p>
      </div>
    );
  else if (error !== '' && entries.length === 0) content = <></>;
  else if (entries.length > 0)
    content = (
      <ul className="trash-list">
        {entries.map((entry) => (
          <TrashRow key={entry.id} entry={entry} busy={busy} onRestore={restore} onPurge={purge} />
        ))}
      </ul>
    );
  return (
    <section>
      <div className="page-heading">
        <div>
          <p className="eyebrow">Récupérer un fichier</p>
          <h1>Corbeille</h1>
        </div>
      </div>
      <p className="muted">
        Les fichiers supprimés et les anciennes versions remplacées restent ici. Ils comptent dans
        votre quota. Une restauration n'écrase jamais un fichier existant.
      </p>
      {errorContent}
      {content}
    </section>
  );
}

function TrashRow({
  entry,
  busy,
  onRestore,
  onPurge,
}: {
  entry: TrashEntry;
  busy: boolean;
  onRestore: (id: string) => Promise<void>;
  onPurge: (id: string) => Promise<void>;
}) {
  function handleRestore() {
    void onRestore(entry.id);
  }
  function handlePurge() {
    void onPurge(entry.id);
  }
  return (
    <li>
      <div>
        <strong>{entry.path}</strong>
        <span className="muted">{new Date(entry.deleted_at * 1000).toLocaleString('fr-FR')}</span>
      </div>
      <div className="button-row">
        <button onClick={handleRestore} disabled={busy}>
          Restaurer
        </button>
        <button onClick={handlePurge} disabled={busy}>
          Supprimer définitivement
        </button>
      </div>
    </li>
  );
}
