import { translate, useLanguage } from './language';
import { useState, useEffect, useRef } from 'preact/hooks';
import { api, errorMessage, formString } from './api';
import { Icon } from './icons';
import { usePreviewSettings, type PreviewSettings } from './preview-settings';
import { AdminConfirmation } from './admin-confirmation';

const MIB = 1024 * 1024;

export function parsePreviewLimit(value: string, maximum: number): number {
  const number = Number(value);
  if (value.trim() === '' || !Number.isFinite(number) || number < 0 || number > maximum) {
    throw new Error(
      translate(
        `Enter a size between 0 and ${maximum} MiB.`,
        `Saisissez une taille entre 0 et ${maximum} Mio.`,
      ),
    );
  }
  return Math.round(number * MIB);
}

function PreviewSettingsDialog({
  settings,
  onClose,
  onSaved,
}: {
  settings: PreviewSettings;
  onClose: () => void;
  onSaved: (settings: PreviewSettings) => void;
}) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  const confirmation = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!busy && error !== '') confirmation.current?.focus();
  }, [busy, error]);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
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
    setBusy(true);
    try {
      const input: PreviewSettings = {
        image_auto_bytes: parsePreviewLimit(formString(data, 'images'), 100),
        pdf_auto_bytes: parsePreviewLimit(formString(data, 'pdf'), 100),
        text_auto_bytes: parsePreviewLimit(formString(data, 'text'), 4),
      };
      const code = confirmation.current?.value ?? '';
      if (confirmation.current !== null) confirmation.current.value = '';
      const saved = await api<PreviewSettings>('/admin/preview-settings', {
        method: 'PATCH',
        body: JSON.stringify(input),
        headers: { 'X-LiteCloud-Admin-Code': code },
      });
      onSaved(saved);
      onClose();
    } catch (reason: unknown) {
      if (reason instanceof Error) setError(reason.message);
      else setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <dialog ref={dialog} onCancel={cancel} aria-labelledby="preview-settings-title">
      <form onSubmit={submit}>
        <h2 id="preview-settings-title">
          {translate('Automatic previews', 'Aperçus automatiques')}
        </h2>
        <p className="muted">
          {translate(
            'Above the limit, users can open the file manually. Set the limit to 0 to require this every time.',
            'Au-delà du seuil, un bouton permet d’ouvrir le fichier volontairement. Mettez 0 pour toujours demander une action.',
          )}
        </p>
        <fieldset disabled={busy}>
          <label>
            {translate('Images (MiB)', 'Images (Mio)')}
            <input
              name="images"
              type="number"
              min="0"
              max="100"
              step="any"
              defaultValue={settings.image_auto_bytes / MIB}
              required
              autoFocus
            />
          </label>
          <label>
            {translate('PDF (MiB)', 'PDF (Mio)')}
            <input
              name="pdf"
              type="number"
              min="0"
              max="100"
              step="any"
              defaultValue={settings.pdf_auto_bytes / MIB}
              required
            />
          </label>
          <label>
            {translate('Text and code (MiB)', 'Textes et code (Mio)')}
            <input
              name="text"
              type="number"
              min="0"
              max="4"
              step="any"
              defaultValue={settings.text_auto_bytes / MIB}
              required
            />
          </label>
        </fieldset>
        <AdminConfirmation busy={busy} inputRef={confirmation} />
        {feedback}
        <div className="button-row">
          <button type="button" onClick={onClose} disabled={busy}>
            {translate('Cancel', 'Annuler')}
          </button>
          <button type="submit" className="primary" disabled={busy}>
            {translate('Save', 'Enregistrer')}
          </button>
        </div>
      </form>
    </dialog>
  );
}

export function AdminPreviewSettings() {
  useLanguage();
  const { settings, error, update } = usePreviewSettings();
  const [editing, setEditing] = useState(false);
  const [saved, setSaved] = useState(false);
  function edit() {
    setSaved(false);
    setEditing(true);
  }
  function close() {
    setEditing(false);
  }
  function changed(settings: PreviewSettings) {
    update(settings);
    setSaved(true);
  }
  let values = (
    <p className="muted">{translate('Loading settings…', 'Chargement des réglages…')}</p>
  );
  if (error !== '')
    values = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  if (settings !== null)
    values = (
      <dl className="preview-settings-values">
        <div>
          <dt>Images</dt>
          <dd>
            {settings.image_auto_bytes / MIB}
            {translate(' MiB', ' Mio')}
          </dd>
        </div>
        <div>
          <dt>PDF</dt>
          <dd>
            {settings.pdf_auto_bytes / MIB}
            {translate(' MiB', ' Mio')}
          </dd>
        </div>
        <div>
          <dt>{translate('Text and code', 'Textes et code')}</dt>
          <dd>
            {settings.text_auto_bytes / MIB}
            {translate(' MiB', ' Mio')}
          </dd>
        </div>
      </dl>
    );
  let feedback = null;
  if (saved)
    feedback = (
      <p role="status" className="admin-saved">
        {translate('Preview settings saved.', 'Réglages des aperçus enregistrés.')}
      </p>
    );
  let dialog = null;
  if (editing && settings !== null)
    dialog = <PreviewSettingsDialog settings={settings} onClose={close} onSaved={changed} />;
  return (
    <section className="card admin-preview-settings" aria-labelledby="admin-preview-heading">
      <div className="admin-settings-heading">
        <div>
          <h2 id="admin-preview-heading">
            {translate('Automatic previews', 'Aperçus automatiques')}
          </h2>
          <p className="muted">
            {translate(
              "Loading limits for all accounts. Previews render on the user's device.",
              'Seuils de chargement pour l’ensemble des comptes. Le rendu reste sur l’appareil.',
            )}
          </p>
        </div>
        <button
          className="icon-button"
          onClick={edit}
          disabled={settings === null}
          aria-label={translate('Edit preview settings', 'Modifier les réglages des aperçus')}
        >
          <Icon name="rename" />
        </button>
      </div>
      {values}
      {feedback}
      {dialog}
    </section>
  );
}
