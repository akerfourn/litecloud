import type { ComponentChildren } from 'preact';
import { useEffect, useState, useErrorBoundary } from 'preact/hooks';
import { lazy, Suspense } from 'preact/compat';
import { api, errorMessage, HttpError, post, type User } from './api';
import { FileBrowser } from './file-browser';
import { Login } from './login';
import { Trash } from './trash';
import { Approval } from './approval';
import { useUploads } from './uploads';
import { useTheme } from './preferences';
import { Brand } from './icons';
import { ThemeButton, Workspace, type WorkspaceView } from './workspace';
import { TransferPanel } from './transfer-panel';
import { PreviewSettingsProvider } from './preview-settings';
import { accessToken } from './account-links';

const AdminPage = lazy(() => import('./admin-page'));
const ProfilePage = lazy(() => import('./profile-page'));
const AccountAccess = lazy(() => import('./account-access'));
const PublicShare = lazy(() => import('./public-share'));
const SharesPage = lazy(() => import('./shares-page'));

interface PublicAccess {
  kind: 'account' | 'share';
  token: string | null;
}

function readPublicAccess(): PublicAccess | null {
  if (location.pathname !== '/access' && location.pathname !== '/s') return null;
  const token = accessToken(location.hash);
  if (location.pathname === '/s') return { kind: 'share', token };
  history.replaceState(null, '', location.pathname + location.search);
  return { kind: 'account', token };
}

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
  onUserChanged,
  dark,
  onTheme,
}: ThemeProps & { user: User; onSignedOut: () => void; onUserChanged: (user: User) => void }) {
  const [view, setView] = useState<WorkspaceView>(() => {
    if (location.pathname === '/admin' && user.can_admin) return 'admin';
    if (location.pathname === '/profile') return 'profile';
    if (location.pathname === '/shares') return 'shares';
    return 'files';
  });
  useEffect(() => {
    function navigateBack() {
      if (location.pathname === '/admin' && user.can_admin) setView('admin');
      else if (location.pathname === '/profile') setView('profile');
      else if (location.pathname === '/shares') setView('shares');
      else setView('files');
    }
    window.addEventListener('popstate', navigateBack);
    return () => window.removeEventListener('popstate', navigateBack);
  }, [user.can_admin]);
  function navigate(next: WorkspaceView) {
    if (next === 'admin' && !user.can_admin) return;
    let path = '/';
    if (next === 'admin') path = '/admin';
    if (next === 'profile') path = '/profile';
    if (next === 'shares') path = '/shares';
    if (location.pathname !== path) history.pushState(null, '', path);
    setView(next);
  }
  async function refreshUser() {
    onUserChanged(await api<User>('/auth/me'));
  }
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
  const uploads = useUploads(user.username, uploaded);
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
  if (view === 'shares')
    content = (
      <Suspense fallback={<p role="status">Chargement des partages…</p>}>
        <SharesPage />
      </Suspense>
    );
  if (view === 'profile')
    content = (
      <Suspense fallback={<p role="status">Chargement du profil…</p>}>
        <ProfilePage user={user} onSessionChanged={refreshUser} onPasswordChanged={onSignedOut} />
      </Suspense>
    );
  if (view === 'admin' && user.can_admin)
    content = (
      <Suspense fallback={<p role="status">Chargement de l'administration…</p>}>
        <AdminPage onQuotaChanged={changed} />
      </Suspense>
    );
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <PreviewSettingsProvider>
      <Workspace
        user={user}
        view={view}
        revision={quotaRevision}
        dark={dark}
        onTheme={onTheme}
        onView={navigate}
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
    </PreviewSettingsProvider>
  );
}

function Application({ dark, onTheme }: ThemeProps) {
  const [access, setAccess] = useState(readPublicAccess);
  useEffect(() => {
    function receiveAccessLink() {
      if ((location.pathname !== '/access' && location.pathname !== '/s') || location.hash === '')
        return;
      setAccess(readPublicAccess());
    }
    window.addEventListener('hashchange', receiveAccessLink);
    return () => window.removeEventListener('hashchange', receiveAccessLink);
  }, []);
  const [user, setUser] = useState<User | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [flow, setFlow] = useState(() => new URLSearchParams(location.hash.slice(1)).get('flow'));
  useEffect(() => {
    if (access !== null) return;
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
  if (access !== null) {
    let destination = (
      <AccountAccess key={`account:${access.token ?? 'invalid'}`} token={access.token} />
    );
    if (access.kind === 'share')
      destination = <PublicShare key={`share:${access.token ?? 'invalid'}`} token={access.token} />;
    content = <Suspense fallback={<p role="status">Ouverture du lien…</p>}>{destination}</Suspense>;
  } else if (loading)
    content = (
      <div className="boot-state" role="status">
        <span className="spinner" />
        <p>Ouverture de votre espace…</p>
      </div>
    );
  else if (user !== null && flow !== null)
    content = <Approval flow={flow} username={user.username} onCancel={dismissFlow} />;
  else if (user !== null)
    return (
      <Home
        user={user}
        onSignedOut={signedOut}
        onUserChanged={setUser}
        dark={dark}
        onTheme={onTheme}
      />
    );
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
