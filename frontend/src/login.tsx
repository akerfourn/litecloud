import { useState } from 'preact/hooks';
import { errorMessage, formString, post, type User } from './api';

interface LoginProps {
  onLogin: (user: User) => void;
}

export function Login({ onLogin }: LoginProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  function handleSubmit(event: SubmitEvent) {
    void submit(event);
  }
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    setBusy(true);
    setError('');
    try {
      const user = await post<User>('/auth/login', {
        username: formString(data, 'username'),
        password: formString(data, 'password'),
      });
      form.reset();
      onLogin(user);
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
  let label = 'Se connecter';
  if (busy) label = 'Connexion…';

  return (
    <section className="login-card">
      <p className="eyebrow">Bienvenue chez vous</p>
      <h1>
        Vos fichiers.
        <br />
        Tout simplement.
      </h1>
      <p className="muted">Connectez-vous à votre espace personnel.</p>
      <form onSubmit={handleSubmit}>
        <label>
          Identifiant
          <input
            name="username"
            autoComplete="username"
            required
            maxLength={64}
            autoCapitalize="none"
            spellcheck={false}
          />
        </label>
        <label>
          Mot de passe
          <input
            name="password"
            type="password"
            autoComplete="current-password"
            required
            maxLength={1024}
          />
        </label>
        {errorContent}
        <button className="primary" type="submit" disabled={busy}>
          {label}
        </button>
      </form>
    </section>
  );
}
