import { useState } from 'preact/hooks';
import { api, errorMessage } from './api';
import { translate, useLanguage, type Language } from './language';
import { LanguageSelect } from './language-select';

interface AccountLanguageSelectProps {
  preference: Language | null;
  defaultLanguage: Language;
  onSaved: (language: Language | null) => void;
}

export function AccountLanguageSelect({
  preference,
  defaultLanguage,
  onSaved,
}: AccountLanguageSelectProps) {
  useLanguage();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function save(language: Language | null) {
    if (busy || language === preference) return;
    setError('');
    setBusy(true);
    try {
      await api<void>('/auth/language', {
        method: 'PATCH',
        body: JSON.stringify({ preferred_language: language }),
      });
      onSaved(language);
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }

  function change(language: Language | null) {
    void save(language);
  }

  let feedback = null;
  if (error !== '')
    feedback = (
      <small className="error" role="alert">
        {error}
      </small>
    );
  return (
    <div className="account-language">
      <LanguageSelect
        label={translate('Account language', 'Langue du compte')}
        value={preference}
        defaultLanguage={defaultLanguage}
        disabled={busy}
        onChange={change}
      />
      {feedback}
    </div>
  );
}
