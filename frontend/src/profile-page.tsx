import { translate, useLanguage } from './language';
import { formatSize, type User } from './api';
import { Icon } from './icons';
import { SecurityPanel } from './security-panel';
import './profile.css';

interface ProfilePageProps {
  user: User;
  onSessionChanged: () => Promise<void>;
  onPasswordChanged: () => void;
}

export default function ProfilePage({
  user,
  onSessionChanged,
  onPasswordChanged,
}: ProfilePageProps) {
  useLanguage();
  let role = translate('User', 'Utilisateur');
  if (user.is_admin) role = translate('Administrator', 'Administrateur');
  return (
    <section className="profile-page" aria-labelledby="profile-title">
      <div className="page-heading">
        <div>
          <p className="eyebrow">{translate('YOUR ACCOUNT', 'VOTRE ESPACE, VOS ACCÈS')}</p>
          <h1 id="profile-title">{translate('My profile', 'Mon profil')}</h1>
        </div>
      </div>
      <section className="card profile-account" aria-labelledby="profile-account-title">
        <div className="profile-section-heading">
          <span className="profile-section-icon">
            <Icon name="user" />
          </span>
          <div>
            <h2 id="profile-account-title">
              {translate('Account information', 'Informations du compte')}
            </h2>
            <p className="muted">
              {translate(
                'Your identity and storage on this server.',
                'Votre identité et votre espace sur ce serveur.',
              )}
            </p>
          </div>
        </div>
        <dl className="profile-details">
          <div>
            <dt>{translate('Username', 'Identifiant')}</dt>
            <dd>{user.username}</dd>
          </div>
          <div>
            <dt>{translate('Role', 'Rôle')}</dt>
            <dd>{role}</dd>
          </div>
          <div>
            <dt>{translate('Storage quota', 'Quota de stockage')}</dt>
            <dd>{formatSize(user.quota)}</dd>
          </div>
        </dl>
        <p className="muted profile-readonly">
          {translate(
            'Your server administrator manages these details.',
            'Ces informations sont gérées par l’administrateur du serveur.',
          )}
        </p>
      </section>
      <SecurityPanel
        isAdmin={user.is_admin}
        onSessionChanged={onSessionChanged}
        onPasswordChanged={onPasswordChanged}
      />
    </section>
  );
}
