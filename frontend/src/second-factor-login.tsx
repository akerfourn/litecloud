import { translate, useLanguage } from './language';
import { useState } from 'preact/hooks';
import { errorMessage, formString, post, type User } from './api';
import { Icon } from './icons';

export function SecondFactorLogin({
  challenge,
  onLogin,
  onBack,
}: {
  challenge: string;
  onLogin: (user: User) => void;
  onBack: () => void;
}) {
  useLanguage();
  const [recovery, setRecovery] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  function toggleRecovery() {
    setRecovery((value) => !value);
    setError('');
  }
  function submit(event: SubmitEvent) {
    void complete(event);
  }
  async function complete(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    setBusy(true);
    setError('');
    try {
      const user = await post<User>('/auth/login/totp', {
        challenge,
        code: formString(new FormData(form), 'code').replace(/\s/g, ''),
      });
      form.reset();
      onLogin(user);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  let label = translate('Authenticator code', "Code de l'application d'authentification");
  let help = translate(
    'Enter the 6-digit code from your phone.',
    'Saisissez le code à 6 chiffres affiché sur votre téléphone.',
  );
  let toggleLabel = translate('Use a recovery code', 'Utiliser un code de secours');
  let inputMode: 'numeric' | 'text' = 'numeric';
  if (recovery) {
    label = translate('Recovery code', 'Code de secours');
    help = translate(
      'Each recovery code can be used once.',
      "Chaque code de secours n'est utilisable qu'une seule fois.",
    );
    toggleLabel = translate('Use my authenticator', "Utiliser mon application d'authentification");
    inputMode = 'text';
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section className="login-card card mfa-login">
      <span className="login-emblem">
        <Icon name="shield" />
      </span>
      <p className="eyebrow">{translate('TWO-FACTOR AUTHENTICATION', 'UN ACCÈS BIEN PROTÉGÉ')}</p>
      <h1>{translate('Verify your sign-in.', 'Une dernière vérification.')}</h1>
      <p className="muted">{help}</p>
      <form onSubmit={submit}>
        <label>
          {label}
          <input
            key={inputMode}
            name="code"
            inputMode={inputMode}
            autoComplete="one-time-code"
            autoCapitalize="none"
            spellcheck={false}
            maxLength={64}
            required
          />
        </label>
        {errorContent}
        <button className="primary" type="submit" disabled={busy}>
          {translate('Verify sign-in', 'Valider la connexion')}
        </button>
      </form>
      <div className="mfa-actions">
        <button onClick={toggleRecovery} disabled={busy}>
          {toggleLabel}
        </button>
        <button onClick={onBack} disabled={busy}>
          {translate('Back to sign-in', 'Revenir à la connexion')}
        </button>
      </div>
    </section>
  );
}
