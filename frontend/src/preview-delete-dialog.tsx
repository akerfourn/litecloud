import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';

export function PreviewDeleteDialog({
  entry,
  onClose,
  onDeleted,
}: {
  entry: FileEntry;
  onClose: () => void;
  onDeleted: (entry: FileEntry) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  function cancel(event: Event) {
    if (busy) event.preventDefault();
    else onClose();
  }
  async function remove() {
    setBusy(true);
    setError('');
    try {
      await api('/trash', {
        method: 'POST',
        body: JSON.stringify({ path: entry.path }),
        headers: { 'If-Match': `"${entry.etag}"` },
      });
      onDeleted(entry);
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }
  function confirm() {
    void remove();
  }
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <dialog ref={dialog} onCancel={cancel} aria-labelledby="preview-delete-title">
      <h2 id="preview-delete-title">Mettre à la corbeille ?</h2>
      <p className="muted">{entry.name} pourra être restauré depuis la corbeille.</p>
      {feedback}
      <div className="button-row">
        <button onClick={onClose} disabled={busy} autoFocus>
          Annuler
        </button>
        <button className="primary" onClick={confirm} disabled={busy}>
          Mettre à la corbeille
        </button>
      </div>
    </dialog>
  );
}
