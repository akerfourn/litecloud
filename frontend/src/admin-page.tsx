import { translate, useLanguage, type Language } from './language';
import type { ComponentChildren } from 'preact';
import { useState } from 'preact/hooks';
import { Icon } from './icons';
import { useAdminAccounts, type AdminAccount } from './admin-accounts';
import { AdminAccountRow } from './admin-account-row';
import { AdminQuotaDialog } from './admin-quota-dialog';
import './admin.css';
import { AdminPreviewSettings } from './admin-preview-settings';
import { RefreshButton } from './refresh-button';
import { AdminAccountLinks } from './admin-account-links';
import type { AccountLinkAction } from './account-links';
import { AdminLanguageSettings } from './admin-language-settings';

interface AdminPageProps {
  onQuotaChanged: () => void;
  defaultLanguage: Language;
  onDefaultLanguageChanged: (language: Language) => void;
}

export default function AdminPage({
  onQuotaChanged,
  defaultLanguage,
  onDefaultLanguageChanged,
}: AdminPageProps) {
  useLanguage();
  const { accounts, usage, loading, refreshing, error, refresh, updateQuota } = useAdminAccounts();
  const [editing, setEditing] = useState<AdminAccount | null>(null);
  const [message, setMessage] = useState('');
  const [linkAction, setLinkAction] = useState<AccountLinkAction | null>(null);
  const [linksRevision, setLinksRevision] = useState(0);
  function invite() {
    setLinkAction({ kind: 'invite' });
  }
  function resetPassword(account: AdminAccount) {
    setLinkAction({ kind: 'password_reset', username: account.username });
  }
  function refreshAll() {
    refresh();
    setLinksRevision((value) => value + 1);
  }

  function edit(account: AdminAccount) {
    setMessage('');
    setEditing(account);
  }
  function close() {
    setEditing(null);
  }
  function saved(username: string, quota: number) {
    updateQuota(username, quota);
    setMessage(translate(`Quota saved for ${username}.`, `Quota de ${username} enregistré.`));
    onQuotaChanged();
  }

  let content: ComponentChildren = (
    <p role="status">{translate('Loading accounts…', 'Chargement des comptes…')}</p>
  );
  if (!loading && (error === '' || accounts.length > 0)) {
    content = (
      <div className="card admin-accounts">
        <table
          className="admin-users-table"
          aria-label={translate('Server users', 'Utilisateurs du serveur')}
        >
          <thead>
            <tr>
              <th scope="col">{translate('Account', 'Compte')}</th>
              <th scope="col">{translate('Access', 'Accès')}</th>
              <th scope="col">{translate('Storage used', 'Stockage utilisé')}</th>
              <th scope="col">
                <span className="sr-only">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {accounts.map((account) => (
              <AdminAccountRow
                key={account.username}
                account={account}
                usage={usage.get(account.username)}
                onEdit={edit}
                onResetPassword={resetPassword}
              />
            ))}
          </tbody>
        </table>
      </div>
    );
  }
  let loadError = null;
  if (error !== '') {
    if (accounts.length === 0) content = null;
    loadError = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  }
  let feedback = null;
  if (message !== '')
    feedback = (
      <p className="admin-saved" role="status">
        {message}
      </p>
    );
  let dialog = null;
  if (editing !== null) {
    dialog = (
      <AdminQuotaDialog
        account={editing}
        usage={usage.get(editing.username)}
        onClose={close}
        onSaved={saved}
      />
    );
  }

  return (
    <section className="admin-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">
            {translate('YOUR SERVER, YOUR SETTINGS', 'VOTRE SERVEUR, VOS RÈGLES')}
          </p>
          <h1>Administration</h1>
        </div>
        <div className="admin-heading-actions">
          <span className="admin-access">
            <Icon name="shield" />
            {translate('Access protected by 2FA', 'Accès protégé par 2FA')}
          </span>
          <button className="primary" onClick={invite}>
            <Icon name="plus" />
            {translate('Invite a user', 'Inviter une personne')}
          </button>
        </div>
      </div>
      <div className="admin-toolbar">
        <div>
          <h2>
            {translate('Users ', 'Utilisateurs ')}
            <span className="admin-count">{accounts.length}</span>
          </h2>
          <p className="muted">
            {translate(
              'Manage accounts and storage on this server.',
              "Les comptes et l'espace de votre cloud.",
            )}
          </p>
        </div>
        <RefreshButton
          loading={refreshing}
          onRefresh={refreshAll}
          label={translate('Refresh users', 'Actualiser les utilisateurs')}
        />
      </div>
      {feedback}
      {loadError}
      {content}
      <p className="muted admin-explanation">
        {translate(
          'Usage includes trash and transfers in progress. Reducing a quota preserves existing files.',
          "L'espace utilisé inclut la corbeille et les transferts en préparation. Une baisse de quota conserve les fichiers existants.",
        )}
      </p>
      {dialog}
      <AdminAccountLinks action={linkAction} onAction={setLinkAction} revision={linksRevision} />
      <AdminPreviewSettings />
      <AdminLanguageSettings defaultLanguage={defaultLanguage} onSaved={onDefaultLanguageChanged} />
    </section>
  );
}
