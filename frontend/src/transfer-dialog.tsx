import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, joinPath, type FileEntry } from './api';
import { transferError } from './file-transfer';
import { FolderPicker } from './folder-picker';
import { Icon } from './icons';

interface TransferDialogProps {
  entry: FileEntry;
  operation: 'move' | 'copy';
  directory: string;
  onClose: () => void;
  onDone: () => void;
}

export function TransferDialog({
  entry,
  operation,
  directory,
  onClose,
  onDone,
}: TransferDialogProps) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  const [destination, setDestination] = useState(directory);
  const [name, setName] = useState(entry.name);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const invalid = transferError(entry, destination, name);
  let title = translate('Move', 'Déplacer');
  let confirm = translate('Move here', 'Déplacer ici');
  if (operation === 'copy') {
    title = translate('Copy', 'Copier');
    confirm = translate('Copy here', 'Copier ici');
  }
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  function cancel(event: Event) {
    if (busy) event.preventDefault();
    else onClose();
  }
  function rename(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) {
      setName(event.currentTarget.value);
      setError('');
    }
  }
  function select(directory: string) {
    setDestination(directory);
    setError('');
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!busy && invalid === '') void transfer();
  }
  async function transfer() {
    setBusy(true);
    setError('');
    try {
      await api(`/${operation}`, {
        method: 'POST',
        body: JSON.stringify({
          from: entry.path,
          to: joinPath(destination, name),
          overwrite: false,
        }),
        headers: { 'If-Match': `"${entry.etag}"` },
      });
      onDone();
      onClose();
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
  let validation = null;
  if (invalid !== '')
    validation = (
      <p className="muted" id="transfer-validation">
        {invalid}
      </p>
    );
  return (
    <dialog
      className="transfer-dialog"
      ref={dialog}
      onCancel={cancel}
      aria-labelledby="transfer-title"
      aria-describedby="transfer-source"
    >
      <form onSubmit={submit}>
        <header className="transfer-heading">
          <span className="dialog-emblem">
            <Icon name={operation} />
          </span>
          <div>
            <h2 id="transfer-title">{title}</h2>
            <p id="transfer-source">{entry.name}</p>
          </div>
        </header>
        <fieldset disabled={busy}>
          <legend>
            {translate('Choose a destination folder', 'Choisir le dossier de destination')}
          </legend>
          <FolderPicker source={entry} selected={destination} onSelect={select} />
          <p className="transfer-destination" aria-live="polite">
            <Icon name="folder" />
            <span>
              {translate('My files / ', 'Mes fichiers / ')}
              {destination}
            </span>
          </p>
          <label>
            {translate('Destination name', 'Nom à destination')}
            <input value={name} onInput={rename} required maxLength={1024} />
          </label>
        </fieldset>
        {validation}
        {errorContent}
        <div className="button-row">
          <button type="button" onClick={onClose} disabled={busy}>
            {translate('Cancel', 'Annuler')}
          </button>
          <button type="submit" className="primary" disabled={busy || invalid !== ''}>
            <Icon name={operation} />
            {confirm}
          </button>
        </div>
      </form>
    </dialog>
  );
}
