import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, formString, joinPath, post } from './api';
import type { FileNameAction } from './file-action';
import { Icon } from './icons';

export function FileDialog({
  action,
  onClose,
  onDone,
  directory,
}: {
  action: FileNameAction;
  onClose: () => void;
  onDone: () => void;
  directory: string;
}) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const titles = {
    folder: translate('New folder', 'Nouveau dossier'),
    rename: translate('Rename', 'Renommer'),
  };
  let initial = '';
  if (action.entry !== null) initial = action.entry.name;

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
    if (value.includes('/')) {
      setError(
        translate(
          'Enter a name without a folder separator.',
          'Saisissez un nom sans séparateur de dossier.',
        ),
      );
      return;
    }
    setBusy(true);
    setError('');
    try {
      if (action.kind === 'folder')
        await post('/directories', { path: joinPath(directory, value) });
      else if (action.entry !== null) {
        await api('/move', {
          method: 'POST',
          body: JSON.stringify({
            from: action.entry.path,
            to: joinPath(directory, value),
            overwrite: false,
          }),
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
          {translate('Name', 'Nom')}
          <input name="name" defaultValue={initial} required maxLength={1024} autoFocus />
        </label>
        {errorContent}
        <div className="button-row">
          <button type="button" onClick={onClose} disabled={busy}>
            {translate('Cancel', 'Annuler')}
          </button>
          <button className="primary" type="submit" disabled={busy}>
            {translate('Confirm', 'Confirmer')}
          </button>
        </div>
      </form>
    </dialog>
  );
}
