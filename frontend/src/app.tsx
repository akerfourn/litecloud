import type { ComponentChildren } from 'preact';
import { useEffect, useState, useErrorBoundary } from 'preact/hooks';
import { api, errorMessage, HttpError, post, type User } from './api';
import { FileBrowser } from './file-browser';
import { Login } from './login';
import { SecurityPanel } from './security-panel';
import { Trash } from './trash';
import { Approval } from './approval';
import { useUploads } from './uploads';
import { useTheme } from './preferences';
import { Brand } from './icons';
import { ThemeButton, Workspace, type WorkspaceView } from './workspace';
import { TransferPanel } from './transfer-panel';

interface ThemeProps {
  dark: boolean;
  onTheme: () => void;
}

function PublicShell({ children, dark, onTheme }: ThemeProps & { children: ComponentChildren }) {
  return (
    <div className="public-shell">
      <header>
        <a href="/" aria-label="LiteCloud, accueil">
          <Brand />
        </a>
        <ThemeButton dark={dark} onToggle={onTheme} />
      </header>
      <main>{children}</main>
      <footer>Votre petit cloud personnel. Fait pour l'essentiel.</footer>
    </div>
  );
}

function Home({
  user,
  onSignedOut,
  dark,
  onTheme,
}: ThemeProps & { user: User; onSignedOut: () => void }) {
  const [view, setView] = useState<WorkspaceView>('files');
  const [directory, setDirectory] = useState('');
  const [revision, setRevision] = useState(0);
  const [quotaRevision, setQuotaRevision] = useState(0);
  const [error, setError] = useState('');
  function uploaded() {
    setRevision((value) => value + 1);
    setQuotaRevision((value) => value + 1);
  }
  function changed() {
    setQuotaRevision((value) => value + 1);
  }
  const uploads = useUploads(uploaded);
  async function logout() {
    try {
      uploads.cancel();
      await post('/auth/logout', {});
      onSignedOut();
    } catch (error: unknown) {
      setError(errorMessage(error));
    }
  }
  function signOut() {
    void logout();
  }
  let content = (
    <FileBrowser
      revision={revision}
      directory={directory}
      onDirectory={setDirectory}
      onChanged={changed}
      enqueue={uploads.enqueue}
    />
  );
  if (view === 'trash') content = <Trash onChanged={changed} />;
  if (view === 'security') content = <SecurityPanel onPasswordChanged={onSignedOut} />;
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <Workspace
      user={user}
      view={view}
      revision={quotaRevision}
      dark={dark}
      onTheme={onTheme}
      onView={setView}
      onLogout={signOut}
    >
      {errorContent}
      {content}
      <TransferPanel
        jobs={uploads.jobs}
        busy={uploads.busy}
        onCancel={uploads.cancel}
        onDismiss={uploads.dismiss}
      />
    </Workspace>
  );
}

function Application({ dark, onTheme }: ThemeProps) {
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
      <div className="boot-state" role="status">
        <span className="spinner" />
        <p>Ouverture de votre espace…</p>
      </div>
    );
  else if (user !== null && flow !== null)
    content = <Approval flow={flow} username={user.username} onCancel={dismissFlow} />;
  else if (user !== null)
    return <Home user={user} onSignedOut={signedOut} dark={dark} onTheme={onTheme} />;
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <PublicShell dark={dark} onTheme={onTheme}>
      {errorContent}
      {content}
    </PublicShell>
  );
}

export function App() {
  const error: unknown = useErrorBoundary()[0];
  const theme = useTheme();
  let content = <Application dark={theme.dark} onTheme={theme.toggle} />;
  if (error !== undefined)
    content = (
      <PublicShell dark={theme.dark} onTheme={theme.toggle}>
        <section className="login-card card" role="alert">
          <h1>L'interface a rencontré une erreur.</h1>
          <p>Rechargez la page pour réessayer.</p>
        </section>
      </PublicShell>
    );
  return content;
}
