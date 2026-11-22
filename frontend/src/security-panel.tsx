import { locale, translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, formString, post, type AppToken } from './api';
import { TotpPanel } from './totp-panel';
import { Icon } from './icons';

export function SecurityPanel({
  isAdmin,
  onSessionChanged,
  onPasswordChanged,
}: {
  isAdmin: boolean;
  onSessionChanged: () => Promise<void>;
  onPasswordChanged: () => void;
}) {
  useLanguage();
  const [tokens, setTokens] = useState<AppToken[]>([]);
  const [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState(false);
  const [secret, setSecret] = useState('');
  const [error, setError] = useState('');
  async function totpEnabled() {
    setSecret('');
    setRevision((value) => value + 1);
    await onSessionChanged();
  }
  useEffect(() => {
    const controller = new AbortController();
    void api<AppToken[]>('/auth/tokens', { signal: controller.signal })
      .then(setTokens)
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      });
    return () => controller.abort();
  }, [revision]);
  function handleCreate(event: SubmitEvent) {
    void create(event);
  }
  function handlePassword(event: SubmitEvent) {
    void password(event);
  }

  async function create(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    setBusy(true);
    setError('');
    setSecret('');
    try {
      const result = await post<{ token: string }>('/auth/tokens', {
        name: formString(new FormData(form), 'name'),
      });
      setSecret(result.token);
      form.reset();
      setRevision((value) => value + 1);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function revoke(id: number) {
    setBusy(true);
    setError('');
    try {
      await api(`/auth/tokens/${id}`, { method: 'DELETE' });
      setSecret('');
      setRevision((value) => value + 1);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function password(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    if (data.get('new') !== data.get('confirm')) {
      setError(translate('Passwords do not match.', 'Les mots de passe diffèrent.'));
      return;
    }
    setBusy(true);
    setError('');
    try {
      await post('/auth/password', {
        current_password: formString(data, 'current'),
        new_password: formString(data, 'new'),
      });
      form.reset();
      onPasswordChanged();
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
  let secretContent = null;
  if (secret !== '')
    secretContent = (
      <div className="notice">
        <p>
          {translate(
            'Copy this app password now. It is displayed only once.',
            "Copiez ce mot de passe d'application maintenant. Il ne sera plus affiché ensuite.",
          )}
        </p>
        <input
          className="secret"
          aria-label={translate('App password', "Mot de passe d'application")}
          readOnly
          value={secret}
        />
        <p>
          {translate(
            'Use it with your username in a WebDAV client.',
            'Utilisez-le avec votre identifiant pour un client WebDAV.',
          )}
        </p>
      </div>
    );
  return (
    <section className="profile-security" aria-labelledby="profile-security-title">
      <div className="profile-section-heading">
        <span className="profile-section-icon">
          <Icon name="shield" />
        </span>
        <div>
          <h2 id="profile-security-title">
            {translate('Security and access', 'Sécurité et accès')}
          </h2>
          <p className="muted">
            {translate(
              'Protect your account and manage connected devices.',
              'Protégez votre compte et gérez vos appareils connectés.',
            )}
          </p>
        </div>
      </div>
      {errorContent}
      <div className="settings-grid">
        <TotpPanel isAdmin={isAdmin} onEnabled={totpEnabled} onDisabled={onPasswordChanged} />
        <section className="card">
          <h3>{translate('Connected devices', 'Appareils connectés')}</h3>
          <p className="muted">
            {translate(
              'The Nextcloud app receives its own access after you approve it in the browser.',
              "L'application Nextcloud obtient son propre accès après votre autorisation dans le navigateur.",
            )}
          </p>
          <ul className="token-list">
            {tokens.map((token) => (
              <TokenRow key={token.id} token={token} busy={busy} onRevoke={revoke} />
            ))}
          </ul>
          <form onSubmit={handleCreate}>
            <label>
              {translate('Add a device manually', 'Ajouter un accès manuel')}
              <input
                name="name"
                placeholder={translate('e.g. laptop', 'Ex. ordinateur portable')}
                maxLength={100}
                required
              />
            </label>
            <button type="submit" disabled={busy}>
              {translate('Create app password', "Créer un mot de passe d'application")}
            </button>
          </form>
          {secretContent}
        </section>
        <section className="card">
          <h3>{translate('Change my password', 'Changer mon mot de passe')}</h3>
          <p className="muted">
            {translate(
              'This signs out all sessions and revokes devices and public links. Choose at least 8 characters. A long, unique passphrase is recommended.',
              'Cette action déconnecte toutes les sessions, révoque les appareils et les liens publics. Choisissez au moins 8 caractères ; une phrase de passe longue et unique est conseillée.',
            )}
          </p>
          <form onSubmit={handlePassword}>
            <label>
              {translate('Current password', 'Mot de passe actuel')}
              <input
                name="current"
                type="password"
                autoComplete="current-password"
                required
                maxLength={1024}
              />
            </label>
            <label>
              {translate('New password', 'Nouveau mot de passe')}
              <input
                name="new"
                type="password"
                autoComplete="new-password"
                required
                minLength={8}
                maxLength={1024}
              />
            </label>
            <label>
              {translate('Confirm', 'Confirmer')}
              <input
                name="confirm"
                type="password"
                autoComplete="new-password"
                required
                minLength={8}
                maxLength={1024}
              />
            </label>
            <button type="submit" className="primary" disabled={busy}>
              {translate('Replace and sign out', 'Remplacer et déconnecter')}
            </button>
          </form>
        </section>
      </div>
    </section>
  );
}

function TokenRow({
  token,
  busy,
  onRevoke,
}: {
  token: AppToken;
  busy: boolean;
  onRevoke: (id: number) => Promise<void>;
}) {
  useLanguage();
  function handleRevoke() {
    void onRevoke(token.id);
  }
  return (
    <li>
      <div>
        <strong>{token.name}</strong>
        <span className="muted">
          {new Date(token.created_at * 1000).toLocaleDateString(locale())}
        </span>
      </div>
      <button onClick={handleRevoke} disabled={busy}>
        {translate('Revoke', 'Révoquer')}
      </button>
    </li>
  );
}
