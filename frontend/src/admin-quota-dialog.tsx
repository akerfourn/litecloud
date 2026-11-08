import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formatSize, formString } from './api';
import { Icon } from './icons';
import type { AdminAccount, AdminUsage } from './admin-accounts';
import { quotaBytes } from './admin-quota';
import { AdminConfirmation } from './admin-confirmation';

export function AdminQuotaDialog({
  account,
  usage,
  onClose,
  onSaved,
}: {
  account: AdminAccount;
  usage: AdminUsage | undefined;
  onClose: () => void;
  onSaved: (username: string, quota: number) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const confirmation = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(String(account.quota / 1024 ** 3));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!busy && error !== '') confirmation.current?.focus();
  }, [busy, error]);
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  function close() {
    dialog.current?.close();
    onClose();
  }
  function cancel(event: Event) {
    event.preventDefault();
    if (!busy) close();
  }
  function changed(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) setValue(event.currentTarget.value);
    setError('');
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !(event.currentTarget instanceof HTMLFormElement)) return;
    const quota = quotaBytes(formString(new FormData(event.currentTarget), 'quota'));
    if (quota === null) {
      setError('Indiquez un quota positif inférieur à 8 millions de Gio.');
      return;
    }
    void save(quota);
  }
  async function save(quota: number) {
    setBusy(true);
    setError('');
    try {
      const code = confirmation.current?.value ?? '';
      if (confirmation.current !== null) confirmation.current.value = '';
      await api(`/admin/users/${encodeURIComponent(account.username)}/quota`, {
        method: 'PATCH',
        body: JSON.stringify({ quota }),
        headers: { 'X-LiteCloud-Admin-Code': code },
      });
      onSaved(account.username, quota);
      close();
    } catch (reason: unknown) {
      setError(errorMessage(reason));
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
  let storage = (
    <p>
      Quota actuel : <strong>{formatSize(account.quota)}</strong>
    </p>
  );
  if (usage !== undefined && usage.used !== null)
    storage = (
      <p>
        <strong>{formatSize(usage.used)}</strong> utilisés sur {formatSize(account.quota)}, dont{' '}
        {formatSize(usage.trash ?? 0)} dans la corbeille.
      </p>
    );
  let explanation = 'Une baisse du quota conserve les fichiers existants.';
  const draft = quotaBytes(value);
  if (usage !== undefined && usage.used !== null && draft !== null && draft < usage.used)
    explanation =
      "Ce quota est inférieur à l'espace utilisé. Les fichiers sont conservés ; les nouveaux envois seront limités.";
  return (
    <dialog
      ref={dialog}
      className="admin-quota-dialog"
      onCancel={cancel}
      aria-labelledby="admin-quota-title"
      aria-describedby="admin-quota-user"
    >
      <form onSubmit={submit}>
        <header className="admin-dialog-heading">
          <span className="dialog-emblem">
            <Icon name="rename" />
          </span>
          <div>
            <h2 id="admin-quota-title">Modifier le quota</h2>
            <p id="admin-quota-user">{account.username}</p>
          </div>
        </header>
        <div className="admin-dialog-storage">{storage}</div>
        <label>
          Quota en Gio
          <input
            name="quota"
            type="number"
            min="0.000000001"
            step="any"
            value={value}
            onInput={changed}
            required
            autoFocus
            disabled={busy}
          />
        </label>
        <p className="muted admin-quota-explanation">{explanation}</p>
        <AdminConfirmation busy={busy} inputRef={confirmation} />
        {errorContent}
        <div className="button-row">
          <button type="button" onClick={close} disabled={busy}>
            Annuler
          </button>
          <button className="primary" type="submit" disabled={busy || draft === account.quota}>
            Enregistrer
          </button>
        </div>
      </form>
    </dialog>
  );
}
