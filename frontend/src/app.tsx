import { useEffect, useState, useErrorBoundary } from 'preact/hooks';
import { api, errorMessage, formatSize, HttpError, post, type User } from './api';
import { FileBrowser } from './file-browser';
import { Login } from './login';
import { SecurityPanel } from './security-panel';
import { Trash } from './trash';
import { Approval } from './approval';
import { useUploads, type UploadJob } from './uploads';

function UploadRow({ job }: { job: UploadJob }) {
  const labels = {
    waiting: 'En attente',
    uploading: 'Envoi',
    done: 'Terminé',
    error: 'Échec',
    cancelled: 'Annulé',
  };
  let detail = `${labels[job.status]} · ${formatSize(job.file.size)}`;
  if (job.message !== '') detail = job.message;
  return (
    <li>
      <div>
        <strong>{job.file.name}</strong>
        <span>{detail}</span>
      </div>
      <progress max={1} value={job.progress} aria-label={`Progression de ${job.file.name}`} />
    </li>
  );
}

function Home({ user, onSignedOut }: { user: User; onSignedOut: () => void }) {
  const [view, setView] = useState('files');
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState('');
  function uploaded() {
    setRevision((value) => value + 1);
  }
  const uploads = useUploads(uploaded);
  function showFiles() {
    setView('files');
  }
  function showTrash() {
    setView('trash');
  }
  function showSecurity() {
    setView('security');
  }
  async function logout() {
    try {
      uploads.cancel();
      await post('/auth/logout', {});
      onSignedOut();
    } catch (error: unknown) {
      setError(errorMessage(error));
    }
  }
  function handleLogout() {
    void logout();
  }
  let content = <FileBrowser revision={revision} enqueue={uploads.enqueue} />;
  if (view === 'trash') content = <Trash />;
  if (view === 'security') content = <SecurityPanel onPasswordChanged={onSignedOut} />;
  let transferContent = null;
  if (uploads.jobs.length > 0) {
    let action = <button onClick={uploads.dismiss}>Fermer</button>;
    if (uploads.busy) action = <button onClick={uploads.cancel}>Annuler les envois</button>;
    transferContent = (
      <section className="upload-panel" aria-label="Transferts">
        <div className="card-heading">
          <h2>Transferts</h2>
          {action}
        </div>
        <p className="hint">Un envoi à la fois. Vous pouvez continuer à parcourir vos fichiers.</p>
        <ul>
          {uploads.jobs.map((job) => (
            <UploadRow key={job.id} job={job} />
          ))}
        </ul>
      </section>
    );
  }
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <>
      <div className="workspace-bar">
        <nav aria-label="Navigation principale">
          <button onClick={showFiles} aria-pressed={view === 'files'}>
            Mes fichiers
          </button>
          <button onClick={showTrash} aria-pressed={view === 'trash'}>
            Corbeille
          </button>
          <button onClick={showSecurity} aria-pressed={view === 'security'}>
            Sécurité
          </button>
        </nav>
        <div className="account">
          <span>{user.username}</span>
          <button onClick={handleLogout}>Déconnexion</button>
        </div>
      </div>
      {errorContent}
      {content}
      {transferContent}
    </>
  );
}

function Application() {
  const [user, setUser] = useState<User | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [flow, setFlow] = useState(() => new URLSearchParams(location.hash.slice(1)).get('flow'));
  useEffect(() => {
    if (location.hash !== '') history.replaceState(null, '', location.pathname + location.search);
    const controller = new AbortController();
    void api<User>('/auth/me', { signal: controller.signal })
      .then((user) => {
        if (!controller.signal.aborted) setUser(user);
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted && !(error instanceof HttpError && error.status === 401))
          setError(errorMessage(error));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    function expired() {
      setUser(null);
    }
    window.addEventListener('litecloud-session-expired', expired);
    return () => {
      controller.abort();
      window.removeEventListener('litecloud-session-expired', expired);
    };
  }, []);
  function signedOut() {
    setUser(null);
  }
  function signedIn(user: User) {
    setError('');
    setUser(user);
  }
  function dismissFlow() {
    setFlow(null);
  }
  let content = <Login onLogin={signedIn} />;
  if (loading)
    content = (
      <p className="empty-state" role="status">
        Ouverture de votre espace…
      </p>
    );
  else if (user !== null && flow !== null)
    content = <Approval flow={flow} username={user.username} onCancel={dismissFlow} />;
  else if (user !== null) content = <Home user={user} onSignedOut={signedOut} />;
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <>
      {errorContent}
      {content}
    </>
  );
}

export function App() {
  const error: unknown = useErrorBoundary()[0];
  let content = <Application />;
  if (error !== undefined)
    content = (
      <section className="card" role="alert">
        <h1>L'interface a rencontré une erreur.</h1>
        <p>Rechargez la page pour réessayer.</p>
      </section>
    );
  return (
    <div className="app-shell">
      <header className="site-header">
        <a className="brand" href="/" aria-label="LiteCloud, accueil">
          <span className="brand-mark" aria-hidden="true">
            L
          </span>
          LiteCloud
        </a>
        <span className="development-label">Votre cloud personnel</span>
      </header>
      <main>{content}</main>
      <footer>Un petit cloud. De la place pour l'essentiel.</footer>
    </div>
  );
}
