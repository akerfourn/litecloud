import { useEffect, useRef, useState } from 'preact/hooks';
import { AdminConfirmation } from './admin-confirmation';
import { api, errorMessage, formString } from './api';
import { Icon } from './icons';
import { isLanguage, translate, useLanguage, type Language } from './language';
import { LanguageOptions } from './language-select';

interface LanguageSettingsProps {
  defaultLanguage: Language;
  onSaved: (language: Language) => void;
}

function LanguageSettingsDialog({
  defaultLanguage,
  onSaved,
  onClose,
}: LanguageSettingsProps & { onClose: () => void }) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  const confirmation = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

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

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !(event.currentTarget instanceof HTMLFormElement)) return;
    const form = new FormData(event.currentTarget);
    const language = formString(form, 'default_language');
    if (!isLanguage(language)) return;
    if (language === defaultLanguage) {
      onClose();
      return;
    }

    const code = confirmation.current?.value ?? '';
    if (confirmation.current !== null) confirmation.current.value = '';
    setError('');
    setBusy(true);
    try {
      const saved = await api<{ default_language: Language }>('/admin/language', {
        method: 'PATCH',
        body: JSON.stringify({ default_language: language }),
        headers: { 'X-LiteCloud-Admin-Code': code },
      });
      onSaved(saved.default_language);
      onClose();
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }

  function submit(event: SubmitEvent) {
    void save(event);
  }

  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <dialog ref={dialog} onCancel={cancel} aria-labelledby="instance-language-title">
      <form onSubmit={submit}>
        <h2 id="instance-language-title">
          {translate('Default instance language', 'Langue par défaut de l’instance')}
        </h2>
        <label>
          {translate('Language', 'Langue')}
          <select
            name="default_language"
            className="language-select"
            defaultValue={defaultLanguage}
            disabled={busy}
          >
            <LanguageOptions />
          </select>
        </label>
        <AdminConfirmation busy={busy} inputRef={confirmation} />
        {feedback}
        <div className="button-row">
          <button type="button" disabled={busy} onClick={onClose}>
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

export function AdminLanguageSettings({ defaultLanguage, onSaved }: LanguageSettingsProps) {
  useLanguage();
  const [editing, setEditing] = useState(false);

  function open() {
    setEditing(true);
  }

  function close() {
    setEditing(false);
  }

  let dialog = null;
  if (editing)
    dialog = (
      <LanguageSettingsDialog defaultLanguage={defaultLanguage} onSaved={onSaved} onClose={close} />
    );

  return (
    <section className="card admin-preview-settings" aria-labelledby="instance-language-heading">
      <div className="admin-settings-heading">
        <div>
          <h2 id="instance-language-heading">
            {translate('Default instance language', 'Langue par défaut de l’instance')}
          </h2>
          <p className="muted">
            {translate(
              'Used when an account or browser has no language preference.',
              'Utilisée quand le compte ou le navigateur n’a pas de langue préférée.',
            )}
          </p>
          <p lang={defaultLanguage}>{defaultLanguage === 'fr' ? 'Français' : 'English'}</p>
        </div>
        <button
          className="icon-button"
          onClick={open}
          aria-label={translate('Edit instance language', 'Modifier la langue de l’instance')}
        >
          <Icon name="rename" />
        </button>
      </div>
      {dialog}
    </section>
  );
}
