import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formString, type FileEntry } from './api';
import { Icon } from './icons';
import { localShareDate, sharePeriod, type ShareLink } from './shares';

export function ShareEditDialog({
  entry,
  share,
  onClose,
  onSaved,
}: {
  entry: FileEntry | null;
  share: ShareLink | null;
  onClose: () => void;
  onSaved: (share: ShareLink) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const pending = useRef(false);
  const [protectedLink, setProtectedLink] = useState(share?.password_protected ?? false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  function cancel(event: Event) {
    if (pending.current) event.preventDefault();
    else onClose();
  }
  function togglePassword() {
    setProtectedLink((value) => !value);
  }
  function submit(event: SubmitEvent) {
    void save(event);
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (pending.current || !(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    const period = sharePeriod(
      formString(data, 'starts_at'),
      formString(data, 'expires_at'),
      share ?? undefined,
    );
    if (typeof period === 'string') {
      setError(period);
      return;
    }
    const body: Record<string, unknown> = { ...period };
    if (!protectedLink) body.password = '';
    else if (formString(data, 'password') !== '') body.password = formString(data, 'password');
    else if (share?.password_protected !== true) {
      setError('Choisissez un mot de passe.');
      return;
    }
    if (share === null) {
      if (entry === null) return;
      body.path = entry.path;
    }
    pending.current = true;
    setBusy(true);
    setError('');
    try {
      let path = '/shares';
      let method = 'POST';
      const headers = new Headers();
      if (share !== null) {
        path += `/${share.id}`;
        method = 'PUT';
      } else if (entry !== null) headers.set('If-Match', `"${entry.etag}"`);
      const saved = await api<ShareLink>(path, { method, headers, body: JSON.stringify(body) });
      form.reset();
      onSaved(saved);
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  let title = 'Créer un lien public';
  let submitLabel = 'Créer le lien';
  if (share !== null) {
    title = 'Modifier le partage';
    submitLabel = 'Enregistrer';
  }
  if (busy) submitLabel = 'Enregistrement…';
  let password = null;
  if (protectedLink) {
    let hint = 'Au moins 8 caractères. Transmettez-le séparément du lien.';
    if (share?.password_protected === true)
      hint = 'Laissez vide pour conserver le mot de passe actuel.';
    password = (
      <label>
        Mot de passe
        <input
          name="password"
          type="password"
          minLength={8}
          maxLength={1024}
          autoComplete="new-password"
          disabled={busy}
          required={share?.password_protected !== true}
        />
        <span className="hint">{hint}</span>
      </label>
    );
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
      className="share-edit-dialog"
      ref={dialog}
      onCancel={cancel}
      aria-labelledby="share-edit-title"
    >
      <form onSubmit={submit}>
        <div className="transfer-heading">
          <span className="dialog-emblem">
            <Icon name="share" />
          </span>
          <div>
            <h2 id="share-edit-title">{title}</h2>
            <p>{share?.path ?? entry?.path}</p>
          </div>
        </div>
        <p className="hint">
          Le destinataire pourra consulter et télécharger ce fichier, sans le modifier.
        </p>
        <label className="share-password-choice">
          <input
            type="checkbox"
            checked={protectedLink}
            onChange={togglePassword}
            disabled={busy}
          />
          Protéger par mot de passe
        </label>
        {password}
        <div className="share-date-fields">
          <label>
            Accessible à partir du
            <input
              type="datetime-local"
              name="starts_at"
              defaultValue={localShareDate(share?.starts_at ?? null)}
              disabled={busy}
              max="9999-12-31T23:59"
            />
          </label>
          <label>
            Accessible jusqu'au
            <input
              type="datetime-local"
              name="expires_at"
              defaultValue={localShareDate(share?.expires_at ?? null)}
              disabled={busy}
              max="9999-12-31T23:59"
            />
          </label>
        </div>
        <p className="hint">
          Dates facultatives, dans votre fuseau horaire (
          {Intl.DateTimeFormat().resolvedOptions().timeZone}). Un champ vide ne pose aucune limite
          de ce côté.
        </p>
        {feedback}
        <div className="button-row">
          <button type="button" onClick={onClose} disabled={busy}>
            Annuler
          </button>
          <button className="primary" type="submit" disabled={busy}>
            {submitLabel}
          </button>
        </div>
      </form>
    </dialog>
  );
}
