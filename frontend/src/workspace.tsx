import { locale, translate, useLanguage } from './language';
import type { ComponentChildren } from 'preact';
import type { User } from './api';
import { Brand, Icon } from './icons';
import { QuotaMeter } from './quota-meter';

export type WorkspaceView = 'files' | 'trash' | 'shares' | 'profile' | 'admin';
interface WorkspaceProps {
  user: User;
  view: WorkspaceView;
  revision: number;
  dark: boolean;
  onTheme: () => void;
  onView: (view: WorkspaceView) => void;
  onLogout: () => void;
  languageControl: ComponentChildren;
  version: string | null | undefined;
  children: ComponentChildren;
}

export function ThemeButton({ dark, onToggle }: { dark: boolean; onToggle: () => void }) {
  useLanguage();
  let icon: 'sun' | 'moon' = 'moon';
  let label = translate('Switch to dark mode', 'Passer en mode sombre');
  if (dark) {
    icon = 'sun';
    label = translate('Switch to light mode', 'Passer en mode clair');
  }
  return (
    <button
      className="icon-button theme-button"
      onClick={onToggle}
      title={label}
      aria-label={label}
    >
      <Icon name={icon} />
    </button>
  );
}

export function Workspace({
  user,
  view,
  revision,
  dark,
  onTheme,
  onView,
  onLogout,
  languageControl,
  version,
  children,
}: WorkspaceProps) {
  useLanguage();
  let versionLabel = translate('Server version…', 'Version du serveur…');
  if (version === null) versionLabel = translate('Version unavailable', 'Version indisponible');
  else if (version !== undefined) versionLabel = `LiteCloud · v${version}`;
  function files() {
    onView('files');
  }
  function trash() {
    onView('trash');
  }
  function profile() {
    onView('profile');
  }
  function shares() {
    onView('shares');
  }
  function admin() {
    onView('admin');
  }
  let adminLink = null;
  if (user.can_admin)
    adminLink = (
      <button onClick={admin} aria-pressed={view === 'admin'}>
        <Icon name="settings" />
        Administration
        <Icon name="chevron" className="nav-arrow" />
      </button>
    );
  const initial = user.username.slice(0, 1).toLocaleUpperCase(locale());
  return (
    <div className="workspace">
      <aside className="workspace-sidebar">
        <a
          className="sidebar-brand"
          href="/"
          aria-label={translate('LiteCloud home', 'LiteCloud, accueil')}
        >
          <Brand />
        </a>
        <p className="nav-label">{translate('WORKSPACE', 'VOTRE QUOTIDIEN, RANGÉ.')}</p>
        <nav
          className="main-navigation"
          aria-label={translate('Main navigation', 'Navigation principale')}
          data-admin={user.can_admin}
        >
          <button onClick={files} aria-pressed={view === 'files'}>
            <Icon name="files" />
            {translate('My files', 'Mes fichiers')}
            <Icon name="chevron" className="nav-arrow" />
          </button>
          <button onClick={trash} aria-pressed={view === 'trash'}>
            <Icon name="trash" />
            {translate('Trash', 'Corbeille')}
            <Icon name="chevron" className="nav-arrow" />
          </button>
          <button onClick={profile} aria-pressed={view === 'profile'}>
            <Icon name="user" />
            {translate('My profile', 'Mon profil')}
            <Icon name="chevron" className="nav-arrow" />
          </button>
          <button onClick={shares} aria-pressed={view === 'shares'}>
            <Icon name="share" />
            {translate('My shares', 'Mes partages')}
            <Icon name="chevron" className="nav-arrow" />
          </button>
          {adminLink}
        </nav>
        <div className="sidebar-bottom">
          <QuotaMeter revision={revision} />
          <p className="sidebar-signature">
            <span />
            {translate('Your personal file server.', 'Votre petit cloud personnel.')}
          </p>
          <span className="server-version">{versionLabel}</span>
        </div>
      </aside>
      <div className="workspace-body">
        <header className="workspace-header">
          <span className="workspace-tagline">
            <Icon name="cloud" />
            {translate('Files and folders, in one place.', "De la place pour l'essentiel.")}
          </span>
          <div className="account-tools">
            {languageControl}
            <ThemeButton dark={dark} onToggle={onTheme} />
            <span className="header-divider" />
            <button
              className="account-profile"
              onClick={profile}
              aria-label={translate('Open my profile', 'Ouvrir mon profil')}
            >
              <span className="avatar" aria-hidden="true">
                {initial}
              </span>
              <span className="account-name">{user.username}</span>
            </button>
            <button
              className="icon-button"
              onClick={onLogout}
              title={translate('Sign out', 'Déconnexion')}
              aria-label={translate('Sign out', 'Déconnexion')}
            >
              <Icon name="logout" />
            </button>
          </div>
        </header>
        <main className="workspace-main">{children}</main>
        <footer className="workspace-footer">
          <Brand />
          <span className="server-version">{versionLabel}</span>
          <span>{translate('Your files. Your workspace.', 'Vos fichiers. Votre espace.')}</span>
        </footer>
      </div>
    </div>
  );
}
