import { Icon } from './icons';
import type { AdminAccount, AdminUsage } from './admin-accounts';
import { StorageUsage } from './storage-usage';

export function AdminAccountRow({
  account,
  usage,
  onEdit,
  onResetPassword,
}: {
  account: AdminAccount;
  usage: AdminUsage | undefined;
  onEdit: (account: AdminAccount) => void;
  onResetPassword: (account: AdminAccount) => void;
}) {
  function edit() {
    onEdit(account);
  }
  function resetPassword() {
    onResetPassword(account);
  }
  let role = 'Compte personnel';
  if (account.is_admin) role = 'Administrateur';
  if (account.is_admin && !account.two_factor_enabled) role = 'Admin · 2FA requis';
  let status = 'Désactivé';
  if (account.enabled) status = 'Actif';
  let mfa = 'Sans 2FA';
  if (account.two_factor_enabled) mfa = '2FA activé';
  return (
    <tr className="admin-account">
      <th scope="row">
        <div className="admin-person">
          <span className="avatar">{account.username.slice(0, 1).toUpperCase()}</span>
          <div>
            <strong>{account.username}</strong>
            <span className="muted">{role}</span>
          </div>
        </div>
      </th>
      <td className="admin-access-cell">
        <div className="admin-badges">
          <span className="admin-badge" data-active={account.enabled}>
            {status}
          </span>
          <span className="admin-badge" data-active={account.two_factor_enabled}>
            <Icon name="shield" />
            {mfa}
          </span>
        </div>
      </td>
      <td className="admin-storage-cell">
        <AccountUsage account={account} usage={usage} />
      </td>
      <td className="admin-actions">
        <button
          onClick={edit}
          aria-label={`Modifier le quota de ${account.username}`}
          title="Modifier le quota"
        >
          <Icon name="rename" />
        </button>
        <button
          onClick={resetPassword}
          disabled={!account.enabled}
          aria-label={`Générer un lien de réinitialisation pour ${account.username}`}
          title="Réinitialiser le mot de passe"
        >
          <Icon name="lock" />
        </button>
      </td>
    </tr>
  );
}

function AccountUsage({
  account,
  usage,
}: {
  account: AdminAccount;
  usage: AdminUsage | undefined;
}) {
  let content = <span className="muted">Calcul de l'espace…</span>;
  if (usage?.failed === true) content = <span className="muted">Calcul indisponible</span>;
  let full = false;
  if (usage !== undefined && usage.used !== null) {
    const used = usage.used;
    full = used >= account.quota;
    content = (
      <StorageUsage
        used={used}
        quota={account.quota}
        label={`Stockage utilisé par ${account.username}`}
        trash={usage.trash ?? 0}
        transfers={usage.transfers ?? 0}
        sizeStatus={usage.size_status}
        detailClassName="admin-usage-detail"
        showPercentage
      />
    );
  }
  return (
    <div className="admin-usage" data-full={full}>
      {content}
    </div>
  );
}
