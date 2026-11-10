import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formString } from './api';
import { AdminConfirmation } from './admin-confirmation';
import { quotaBytes } from './admin-quota';
import { type AccountLinkAction, type IssuedAccountLink, linkExpiry } from './account-links';
import { Icon } from './icons';

interface AdminLinkDialogProps {
  action: AccountLinkAction;
  onClose: () => void;
  onChanged: () => void;
}

function GeneratedLink({ link, onClose }: { link: IssuedAccountLink; onClose: () => void }) {
  const field = useRef<HTMLInputElement>(null);
  const [message, setMessage] = useState('');
  async function copy() {
    try {
      await navigator.clipboard.writeText(link.url);
      setMessage('Lien copié.');
    } catch {
      field.current?.focus();
      field.current?.select();
      setMessage('Le lien est sélectionné. Copiez-le pour le transmettre.');
    }
  }
  function copyLink() {
    void copy();
  }
  return (
    <div className="admin-generated-link">
      <p>Le lien est prêt. Copiez-le et transmettez-le à la personne concernée.</p>
      <label>
        Lien à transmettre
        <input ref={field} name="access-link" value={link.url} readOnly />
      </label>
      <p className="muted">
        Valable jusqu’au {linkExpiry(link.expires_at)}. Le lien ne sera plus affiché après
        fermeture.
      </p>
      <p role="status">{message}</p>
      <div className="button-row">
        <button onClick={onClose}>Fermer</button>
        <button className="primary" onClick={copyLink}>
          <Icon name="copy" />
          Copier le lien
        </button>
      </div>
    </div>
  );
}

export function AdminLinkDialog({ action, onClose, onChanged }: AdminLinkDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const confirmation = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [issued, setIssued] = useState<IssuedAccountLink | null>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  useEffect(() => {
    if (!busy && error !== '') confirmation.current?.focus();
  }, [busy, error]);
  function cancel(event: Event) {
    if (busy) event.preventDefault();
    else onClose();
  }
  function submit(event: SubmitEvent) {
    void save(event);
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !(event.currentTarget instanceof HTMLFormElement)) return;
    const data = new FormData(event.currentTarget);
    setError('');
    let body = '';
    if (action.kind === 'invite') {
      const quota = quotaBytes(formString(data, 'quota'));
      if (quota === null) {
        setError('Indiquez un quota positif en Gio.');
        return;
      }
      body = JSON.stringify({ purpose: 'invite', username: formString(data, 'username'), quota });
    } else if (action.kind === 'password_reset') {
      body = JSON.stringify({ purpose: 'password_reset', username: action.username });
    }
    const code = confirmation.current?.value ?? '';
    if (confirmation.current !== null) confirmation.current.value = '';
    setBusy(true);
    try {
      const headers = { 'X-LiteCloud-Admin-Code': code };
      if (action.kind === 'revoke') {
        await api(`/admin/account-links/${encodeURIComponent(action.link.id)}`, {
          method: 'DELETE',
          headers,
        });
        onChanged();
        onClose();
      } else {
        const link = await api<IssuedAccountLink>('/admin/account-links', {
          method: 'POST',
          body,
          headers,
        });
        setIssued(link);
        onChanged();
      }
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }
  let title = 'Inviter une personne';
  let description =
    'Choisissez son identifiant et son quota. La personne choisira elle-même son mot de passe. Le lien sera valable 7 jours.';
  let fields = (
    <>
      <label>
        Identifiant
        <input
          name="username"
          pattern="[a-z0-9_.-]{1,64}"
          maxLength={64}
          autoComplete="off"
          spellcheck={false}
          required
          autoFocus
          disabled={busy}
        />
      </label>
      <p className="muted">
        Minuscules, chiffres, points, tirets ou underscores. Le compte sera créé à l’acceptation.
      </p>
      <label>
        Quota en Gio
        <input
          name="quota"
          type="number"
          min="0.000000001"
          step="any"
          defaultValue="10"
          required
          disabled={busy}
        />
      </label>
    </>
  );
  if (action.kind === 'password_reset') {
    title = 'Réinitialiser un mot de passe';
    description = `Générer un lien valable 1 heure pour ${action.username}. Le 2FA du compte sera conservé. Les connexions existantes seront révoquées lorsque le mot de passe sera remplacé.`;
    fields = <p className="notice">Un nouveau lien remplace le précédent pour ce compte.</p>;
  }
  if (action.kind === 'revoke') {
    title = 'Révoquer ce lien';
    description = `Le lien destiné à ${action.link.username} ne pourra plus être utilisé. Le compte et ses fichiers sont conservés.`;
    fields = <></>;
  }
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let content = (
    <form onSubmit={submit}>
      <p className="muted">{description}</p>
      {fields}
      <AdminConfirmation inputRef={confirmation} busy={busy} />
      {feedback}
      <div className="button-row">
        <button type="button" onClick={onClose} disabled={busy}>
          Annuler
        </button>
        <button className="primary" type="submit" disabled={busy}>
          Confirmer
        </button>
      </div>
    </form>
  );
  if (issued !== null) content = <GeneratedLink link={issued} onClose={onClose} />;
  return (
    <dialog
      ref={dialog}
      className="admin-link-dialog"
      onCancel={cancel}
      aria-labelledby="admin-link-title"
    >
      <h2 id="admin-link-title">{title}</h2>
      {content}
    </dialog>
  );
}
