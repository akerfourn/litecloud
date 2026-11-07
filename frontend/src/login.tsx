import { useState } from 'preact/hooks';
import { errorMessage, formString, post, type User, type LoginChallenge } from './api';
import { CloudScene } from './cloud-scene';
import { Icon } from './icons';
import { SecondFactorLogin } from './second-factor-login';

export function Login({ onLogin }: { onLogin: (user: User) => void }) {
  const [busy, setBusy] = useState(false);
  const [visible, setVisible] = useState(false);
  const [error, setError] = useState('');
  const [challenge, setChallenge] = useState<string | null>(null);
  function back() {
    setChallenge(null);
    setError('');
  }
  function submit(event: SubmitEvent) {
    void login(event);
  }
  function togglePassword() {
    setVisible((value) => !value);
  }
  async function login(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    setBusy(true);
    setError('');
    try {
      const result = await post<User | LoginChallenge>('/auth/login', {
        username: formString(data, 'username'),
        password: formString(data, 'password'),
      });
      form.reset();
      if ('two_factor_required' in result) setChallenge(result.challenge);
      else onLogin(result);
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  const passwordProps = {
    name: 'password',
    autoComplete: 'current-password',
    autoCapitalize: 'none',
    spellcheck: false,
    required: true,
    maxLength: 1024,
  } as const;
  let passwordField = <input type="password" {...passwordProps} />;
  let passwordLabel = 'Afficher';
  if (visible) {
    passwordField = <input type="text" {...passwordProps} />;
    passwordLabel = 'Masquer';
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let label = 'Entrer dans mon cloud';
  if (busy) label = 'Connexion en cours…';
  if (challenge !== null)
    return <SecondFactorLogin challenge={challenge} onLogin={onLogin} onBack={back} />;
  return (
    <div className="login-layout">
      <section className="login-story">
        <span className="eyebrow">UN PETIT CLOUD, RIEN QU'À VOUS</span>
        <h1>
          Les choses
          <br />
          qui comptent,
          <br />
          <em>bien chez vous.</em>
        </h1>
        <p>
          Les photos qui font sourire. Les projets qui avancent.
          <br />
          Un espace à vous pour garder votre quotidien.
        </p>
        <CloudScene />
        <div className="login-promise">
          <span>
            <Icon name="folder" />
            Bien rangé.
          </span>
          <span>
            <Icon name="cloud" />
            Toujours à portée.
          </span>
          <span>
            <Icon name="shield" />
            Tout personnel.
          </span>
        </div>
      </section>
      <section className="login-form card">
        <span className="login-emblem">
          <Icon name="cloud" />
        </span>
        <h2>
          Bon retour<span className="heading-dot">.</span>
        </h2>
        <p className="muted">Votre espace vous attend.</p>
        <form onSubmit={submit}>
          <label>
            Votre identifiant
            <input
              name="username"
              placeholder="Ex. camille"
              autoComplete="username"
              required
              maxLength={64}
              autoCapitalize="none"
              spellcheck={false}
            />
          </label>
          <label>
            Votre mot de passe
            <span className="password-field">
              {passwordField}
              <button type="button" onClick={togglePassword} aria-pressed={visible}>
                {passwordLabel}
              </button>
            </span>
          </label>
          {errorContent}
          <button className="primary" type="submit" disabled={busy}>
            {label}
            <Icon name="arrow" />
          </button>
        </form>
        <p className="login-help">
          <Icon name="lock" />
          Un accès personnel, un espace à vous.
        </p>
        <p className="login-admin">
          Besoin d'un accès ? Contactez l'administrateur de votre LiteCloud.
        </p>
      </section>
    </div>
  );
}
