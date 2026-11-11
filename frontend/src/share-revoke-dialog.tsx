import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage } from './api';
import type { ShareLink } from './shares';

export function ShareRevokeDialog({
  share,
  onClose,
  onRevoked,
}: {
  share: ShareLink;
  onClose: () => void;
  onRevoked: (id: number) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const pending = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  function cancel(event: Event) {
    if (pending.current) event.preventDefault();
    else onClose();
  }
  async function revoke() {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError('');
    try {
      await api(`/shares/${share.id}`, { method: 'DELETE' });
      onRevoked(share.id);
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  function confirm() {
    void revoke();
  }
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <dialog
      className="share-revoke-dialog"
      ref={dialog}
      onCancel={cancel}
      aria-labelledby="share-revoke-title"
    >
      <h2 id="share-revoke-title">Révoquer ce lien ?</h2>
      <p className="muted">
        Le lien de {share.name} ne permettra plus de nouvel accès. Votre fichier restera dans votre
        espace.
      </p>
      {feedback}
      <div className="button-row">
        <button onClick={onClose} disabled={busy} autoFocus>
          Annuler
        </button>
        <button className="primary" onClick={confirm} disabled={busy}>
          Révoquer le lien
        </button>
      </div>
    </dialog>
  );
}
