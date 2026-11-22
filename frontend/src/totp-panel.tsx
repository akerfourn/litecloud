import { translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, formString, post } from './api';
import { RecoveryCodes, TotpSetupForm, type TotpSetup } from './totp-setup';

interface TotpStatus {
  enabled: boolean;
  recovery_codes_remaining: number;
}

export function TotpPanel({
  isAdmin,
  onEnabled,
  onDisabled,
}: {
  isAdmin: boolean;
  onEnabled: () => Promise<void>;
  onDisabled: () => void;
}) {
  useLanguage();
  const [status, setStatus] = useState<TotpStatus | null>(null);
  const [setup, setSetup] = useState<TotpSetup | null>(null);
  const [codes, setCodes] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    const controller = new AbortController();
    void api<TotpStatus>('/auth/totp', { signal: controller.signal })
      .then(setStatus)
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      });
    return () => controller.abort();
  }, []);
  function submit(event: SubmitEvent) {
    void begin(event);
  }
  function submitDisable(event: SubmitEvent) {
    void disable(event);
  }
  function cancel() {
    void cancelSetup();
  }
  async function cancelSetup() {
    setBusy(true);
    setError('');
    try {
      await api('/auth/totp/setup', { method: 'DELETE' });
      setSetup(null);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  function dismissCodes() {
    setCodes([]);
  }
  function enabled(recoveryCodes: string[]) {
    void finish(recoveryCodes);
  }
  async function finish(recoveryCodes: string[]) {
    setSetup(null);
    setCodes(recoveryCodes);
    setStatus({ enabled: true, recovery_codes_remaining: recoveryCodes.length });
    try {
      await onEnabled();
    } catch (error: unknown) {
      setError(errorMessage(error));
    }
  }
  async function begin(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    setBusy(true);
    setError('');
    try {
      const result = await post<TotpSetup>('/auth/totp/setup', {
        password: formString(new FormData(form), 'password'),
      });
      form.reset();
      setSetup(result);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  async function disable(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    setBusy(true);
    setError('');
    try {
      await post('/auth/totp/disable', {
        password: formString(data, 'password'),
        code: formString(data, 'code').replace(/\s/g, ''),
      });
      form.reset();
      onDisabled();
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  let content = <p>{translate('Loading two-factor settings…', 'Chargement de la protection…')}</p>;
  if (status !== null && !status.enabled)
    content = (
      <>
        <p>
          {translate(
            'Add a verification step from your phone each time you sign in.',
            "Ajoutez une vérification depuis votre téléphone à chaque connexion. Vous choisissez d'activer cette protection pour votre compte.",
          )}
        </p>
        <p>
          {translate(
            "Enabling 2FA signs out other sessions and revokes app passwords and public links. You'll need to reconnect your devices.",
            "L'activation déconnecte les autres sessions et révoque les accès des applications et les liens publics. Vous devrez reconnecter vos appareils.",
          )}
        </p>
        <form onSubmit={submit}>
          <label>
            {translate('Current password', 'Votre mot de passe actuel')}
            <input
              name="password"
              type="password"
              autoComplete="current-password"
              required
              maxLength={1024}
            />
          </label>
          <button className="primary" disabled={busy}>
            {translate('Set up 2FA', 'Configurer le 2FA')}
          </button>
        </form>
      </>
    );
  if (setup !== null)
    content = <TotpSetupForm setup={setup} onEnabled={enabled} onCancel={cancel} />;
  if (status?.enabled === true)
    content = (
      <>
        <p className="mfa-active">
          {translate(
            'Your account is protected by two-factor authentication.',
            'Votre compte est protégé par un second facteur.',
          )}
        </p>
        <p>
          {status.recovery_codes_remaining}
          {translate(
            ' recovery codes available. Each code replaces an authenticator code once.',
            " codes de secours disponibles. Chaque code remplace une validation depuis votre téléphone et ne fonctionne qu'une fois.",
          )}
        </p>
        <details>
          <summary>
            {translate('Disable two-factor authentication', 'Désactiver le second facteur')}
          </summary>
          <p>
            {translate(
              'Your sessions, app passwords, and public links will be revoked. Administrators lose web admin access until they enable 2FA again.',
              "Vos sessions, accès d'application et liens publics seront révoqués. Un compte administrateur perd l'accès à l'administration jusqu'à une nouvelle activation du 2FA.",
            )}
          </p>
          <form onSubmit={submitDisable}>
            <label>
              {translate('Current password', 'Mot de passe actuel')}
              <input
                name="password"
                type="password"
                autoComplete="current-password"
                required
                maxLength={1024}
              />
            </label>
            <label>
              {translate(
                'Current authenticator or recovery code',
                'Code actuel ou code de secours',
              )}
              <input name="code" autoComplete="one-time-code" maxLength={64} required />
            </label>
            <button disabled={busy}>
              {translate('Disable and sign out', 'Désactiver et déconnecter')}
            </button>
          </form>
        </details>
      </>
    );
  if (codes.length > 0) content = <RecoveryCodes codes={codes} onSaved={dismissCodes} />;
  let adminNotice = null;
  if (isAdmin && status?.enabled === false)
    adminNotice = (
      <p className="notice">
        {translate(
          'Your account is an administrator. Enable 2FA to access administration.',
          "Votre compte est désigné administrateur. Activez le 2FA pour accéder à l'administration.",
        )}
      </p>
    );
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section className="card mfa-card">
      <h3>{translate('Two-factor authentication', 'Double authentification')}</h3>
      {adminNotice}
      {errorContent}
      {content}
    </section>
  );
}
