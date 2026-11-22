import { translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, formString, formatSize, post } from './api';
import { type AccountLink, linkExpiry } from './account-links';
import { Icon } from './icons';
import './account-access.css';

export default function AccountAccess({ token }: { token: string | null }) {
  useLanguage();
  const [link, setLink] = useState<AccountLink | null>(null);
  const [loading, setLoading] = useState(token !== null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (token === null) return;
    const controller = new AbortController();
    void api<AccountLink>('/account-links/inspect', {
      method: 'POST',
      body: JSON.stringify({ token }),
      signal: controller.signal,
    })
      .then((link) => {
        if (!controller.signal.aborted) setLink(link);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [token]);
  function submit(event: SubmitEvent) {
    void accept(event);
  }
  async function accept(event: SubmitEvent) {
    event.preventDefault();
    if (busy || token === null || !(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    if (data.get('password') !== data.get('confirm')) {
      setError(translate('Passwords do not match.', 'Les mots de passe diffèrent.'));
      return;
    }
    setBusy(true);
    setError('');
    try {
      await post('/account-links/accept', {
        token,
        password: formString(data, 'password'),
        code: formString(data, 'code').replace(/\s/g, ''),
      });
      form.reset();
      setDone(true);
    } catch (reason: unknown) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  }
  let title = translate('Open your account link', 'Ouvrir votre accès');
  let explanation = translate(
    'This link has no valid token. Open the full link your administrator sent you.',
    'Ce lien ne contient pas de jeton valide. Rouvrez le lien complet transmis par l’administrateur.',
  );
  if (token !== null)
    explanation = translate(
      'If this link has expired, ask your administrator for a new one.',
      'Si ce lien n’est plus valide, demandez un nouveau lien à l’administrateur.',
    );
  let content = <p>{explanation}</p>;
  if (loading)
    content = (
      <p role="status">
        <span className="spinner" />
        {translate(' Checking the link…', ' Vérification du lien…')}
      </p>
    );
  if (link !== null) {
    title = translate('Choose a password', 'Choisir mon mot de passe');
    explanation = translate(
      'Your new password will sign out sessions and apps and revoke public links. Your files and two-factor authentication will be retained.',
      'Le nouveau mot de passe déconnectera les sessions et les applications, et révoquera les liens publics. Vos fichiers et votre double authentification sont conservés.',
    );
    let button = translate('Replace my password', 'Remplacer mon mot de passe');
    if (link.purpose === 'invite') {
      title = translate('Welcome to LiteCloud', 'Bienvenue sur votre cloud');
      explanation = translate(
        `Create your account with a quota of ${formatSize(link.quota)}. Your password stays private.`,
        `Créez votre accès personnel avec un quota de ${formatSize(link.quota)}. Votre mot de passe restera privé.`,
      );
      button = translate('Create my account', 'Créer mon compte');
    }
    let secondFactor = null;
    if (link.second_factor_required)
      secondFactor = (
        <label>
          {translate('2FA or recovery code', 'Code 2FA ou code de secours')}
          <input name="code" autoComplete="one-time-code" maxLength={64} required disabled={busy} />
          <span className="muted">
            {translate(
              'Your account remains protected by two-factor authentication.',
              'Votre compte reste protégé par son second facteur.',
            )}
          </span>
        </label>
      );
    content = (
      <>
        <p className="notice">
          {translate('Account: ', 'Compte : ')}
          <strong>{link.username}</strong>
        </p>
        <p className="muted">{explanation}</p>
        <form onSubmit={submit}>
          <label>
            {translate('New password', 'Nouveau mot de passe')}
            <input
              name="password"
              type="password"
              autoComplete="new-password"
              minLength={8}
              maxLength={1024}
              required
              disabled={busy}
            />
          </label>
          <label>
            {translate('Confirm password', 'Confirmer le mot de passe')}
            <input
              name="confirm"
              type="password"
              autoComplete="new-password"
              minLength={8}
              maxLength={1024}
              required
              disabled={busy}
            />
          </label>
          {secondFactor}
          <button className="primary" type="submit" disabled={busy}>
            {button}
          </button>
        </form>
        <p className="muted access-link-expiry">
          {translate('Link valid until ', 'Lien valable jusqu’au ')}
          {linkExpiry(link.expires_at)}.
        </p>
      </>
    );
  }
  if (done) {
    title = translate('Your password has been saved', 'Votre mot de passe est enregistré');
    content = (
      <>
        <p>
          {translate(
            'You can now sign in with your username and new password.',
            'Vous pouvez maintenant vous connecter avec votre identifiant et votre nouveau mot de passe.',
          )}
        </p>
        <a className="button primary" href="/">
          {translate('Back to home', 'Revenir à l’accueil')}
        </a>
      </>
    );
  }
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section className="card account-access" aria-labelledby="account-access-title">
      <span className="login-emblem">
        <Icon name="lock" />
      </span>
      <h1 id="account-access-title">{title}</h1>
      {feedback}
      {content}
    </section>
  );
}
