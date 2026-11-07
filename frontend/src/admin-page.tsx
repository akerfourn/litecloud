import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, formString } from './api';
import { Icon } from './icons';
import { quotaBytes } from './admin-quota';
import './admin.css';

interface Account {
  username: string;
  quota: number;
  enabled: boolean;
  is_admin: boolean;
  two_factor_enabled: boolean;
}

export default function AdminPage({ onQuotaChanged }: { onQuotaChanged: () => void }) {
  const [users, setUsers] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  useEffect(() => {
    const controller = new AbortController();
    void api<Account[]>('/admin/users', { signal: controller.signal })
      .then(setUsers)
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(error));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, []);
  function saved(username: string, quota: number) {
    setUsers((users) =>
      users.map((user) => {
        if (user.username === username) return { ...user, quota };
        return user;
      }),
    );
    onQuotaChanged();
  }
  let content = <p role="status">Chargement des comptes…</p>;
  if (!loading && error === '')
    content = (
      <div className="admin-accounts">
        {users.map((user) => (
          <AccountRow key={user.username} account={user} onSaved={saved} />
        ))}
      </div>
    );
  if (error !== '')
    content = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section className="admin-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">VOTRE SERVEUR, VOS RÈGLES</p>
          <h1>Administration</h1>
        </div>
        <span className="admin-access">
          <Icon name="shield" />
          Accès protégé par 2FA
        </span>
      </div>
      <div className="card admin-overview">
        <div>
          <h2>Les personnes de votre cloud</h2>
          <p>Gérez l'espace disponible pour chaque compte.</p>
        </div>
        <span className="admin-count">
          {users.length}
          <small>comptes</small>
        </span>
      </div>
      <p className="muted admin-explanation">
        Les quotas sont exprimés en Gio. Une baisse de quota conserve les fichiers existants ; les
        nouveaux envois sont limités par le quota disponible.
      </p>
      {content}
    </section>
  );
}

function AccountRow({
  account,
  onSaved,
}: {
  account: Account;
  onSaved: (username: string, quota: number) => void;
}) {
  const [value, setValue] = useState(String(account.quota / 1024 ** 3));
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  function changed(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) setValue(event.currentTarget.value);
    setMessage('');
    setError('');
  }
  function submit(event: SubmitEvent) {
    void save(event);
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!(event.currentTarget instanceof HTMLFormElement)) return;
    const quota = quotaBytes(formString(new FormData(event.currentTarget), 'quota'));
    if (quota === null) {
      setError('Indiquez un quota positif inférieur à 8 millions de Gio.');
      return;
    }
    setBusy(true);
    setError('');
    setMessage('');
    try {
      await api(`/admin/users/${encodeURIComponent(account.username)}/quota`, {
        method: 'PATCH',
        body: JSON.stringify({ quota }),
      });
      onSaved(account.username, quota);
      setMessage('Quota enregistré.');
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  let role = 'Compte personnel';
  if (account.is_admin) role = 'Administrateur';
  if (account.is_admin && !account.two_factor_enabled) role = 'Admin à activer (2FA requis)';
  let status = 'Désactivé';
  if (account.enabled) status = 'Actif';
  let mfa = '2FA non configuré';
  if (account.two_factor_enabled) mfa = '2FA activé';
  let feedback = null;
  if (message !== '')
    feedback = (
      <p className="admin-saved" role="status">
        {message}
      </p>
    );
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <article className="card admin-account">
      <div className="admin-person">
        <span className="avatar">{account.username.slice(0, 1).toUpperCase()}</span>
        <div>
          <h3>{account.username}</h3>
          <p className="muted">{role}</p>
        </div>
      </div>
      <div className="admin-badges">
        <span className="admin-badge" data-active={account.enabled}>
          {status}
        </span>
        <span className="admin-badge" data-active={account.two_factor_enabled}>
          <Icon name="shield" />
          {mfa}
        </span>
      </div>
      <form onSubmit={submit} className="admin-quota">
        <label>
          Quota en Gio
          <input
            aria-label={`Quota de ${account.username} en Gio`}
            name="quota"
            type="number"
            min="0.000000001"
            step="any"
            value={value}
            onInput={changed}
            required
          />
        </label>
        <button className="primary" disabled={busy || quotaBytes(value) === account.quota}>
          Enregistrer
        </button>
      </form>
      {feedback}
    </article>
  );
}
