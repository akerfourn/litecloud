import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formString, joinPath, post } from './api';
import type { FileAction } from './file-action';
import { Icon } from './icons';

export function FileDialog({
  action,
  onClose,
  onDone,
  directory,
}: {
  action: FileAction;
  onClose: () => void;
  onDone: () => void;
  directory: string;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const titles = {
    folder: 'Nouveau dossier',
    rename: 'Renommer',
    move: 'Déplacer',
    copy: 'Copier',
  };
  let initial = '';
  let fieldLabel = 'Nom';
  if (action.entry !== null) initial = action.entry.name;
  if (action.kind === 'move' || action.kind === 'copy') {
    fieldLabel = 'Chemin de destination depuis Mes fichiers';
    initial = action.entry?.path ?? '';
  }

  function handleSubmit(event: SubmitEvent) {
    void submit(event);
  }
  function handleCancel(event: Event) {
    if (busy) event.preventDefault();
    else onClose();
  }
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const value = formString(new FormData(event.currentTarget), 'name');
    if (
      (action.kind === 'folder' || action.kind === 'rename') &&
      (value.includes('/') || value.includes('\\'))
    ) {
      setError('Saisissez un nom sans séparateur de dossier.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      if (action.kind === 'folder')
        await post('/directories', { path: joinPath(directory, value) });
      else if (action.entry !== null) {
        let to = value;
        if (action.kind === 'rename') to = joinPath(directory, value);
        let endpoint = '/move';
        if (action.kind === 'copy') endpoint = '/copy';
        await api(endpoint, {
          method: 'POST',
          body: JSON.stringify({ from: action.entry.path, to, overwrite: false }),
          headers: { 'If-Match': `"${action.entry.etag}"` },
        });
      }
      onDone();
      onClose();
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
  return (
    <dialog ref={dialog} onCancel={handleCancel} aria-labelledby="file-dialog-title">
      <form onSubmit={handleSubmit}>
        <span className="dialog-emblem">
          <Icon name="folder" />
        </span>
        <h2 id="file-dialog-title">{titles[action.kind]}</h2>
        <label>
          {fieldLabel}
          <input name="name" defaultValue={initial} required maxLength={1024} autoFocus />
        </label>
        {errorContent}
        <div className="button-row">
          <button type="button" onClick={onClose} disabled={busy}>
            Annuler
          </button>
          <button className="primary" type="submit" disabled={busy}>
            Confirmer
          </button>
        </div>
      </form>
    </dialog>
  );
}
