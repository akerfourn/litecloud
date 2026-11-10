import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage } from './api';
import { type AccountLink, type AccountLinkAction, linkExpiry, linkPurpose } from './account-links';
import { AdminLinkDialog } from './admin-link-dialog';
import { Icon } from './icons';

interface AdminAccountLinksProps {
  action: AccountLinkAction | null;
  onAction: (action: AccountLinkAction | null) => void;
  revision: number;
}

function PendingLink({
  link,
  onRevoke,
}: {
  link: AccountLink;
  onRevoke: (action: AccountLinkAction) => void;
}) {
  function revoke() {
    onRevoke({ kind: 'revoke', link });
  }
  return (
    <li>
      <div>
        <strong>{link.username}</strong>
        <span className="muted">
          {linkPurpose(link.purpose)} · Expire le {linkExpiry(link.expires_at)}
        </span>
      </div>
      <button
        className="icon-button"
        onClick={revoke}
        aria-label={`Révoquer le lien pour ${link.username}`}
        title="Révoquer le lien"
      >
        <Icon name="close" />
      </button>
    </li>
  );
}

export function AdminAccountLinks({ action, onAction, revision }: AdminAccountLinksProps) {
  const [links, setLinks] = useState<AccountLink[]>([]);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(true);
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    void api<AccountLink[]>('/admin/account-links', { signal: controller.signal })
      .then((links) => {
        if (!controller.signal.aborted) {
          setLinks(links);
          setError('');
        }
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) {
          setError(errorMessage(reason));
          setLinks([]);
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [revision, refresh]);
  function close() {
    onAction(null);
  }
  function changed() {
    setRefresh((value) => value + 1);
  }
  let content = <p className="muted">Aucun lien en attente.</p>;
  if (loading)
    content = (
      <p className="muted" role="status">
        Chargement des liens…
      </p>
    );
  else if (error !== '')
    content = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  else if (links.length > 0)
    content = (
      <ul className="admin-pending-links">
        {links.map((link) => (
          <PendingLink key={link.id} link={link} onRevoke={onAction} />
        ))}
      </ul>
    );
  let dialog = null;
  if (action !== null)
    dialog = <AdminLinkDialog action={action} onClose={close} onChanged={changed} />;
  return (
    <section className="card admin-account-links" aria-labelledby="admin-links-title">
      <h2 id="admin-links-title">Liens d’accès en attente</h2>
      <p className="muted">
        Invitations et réinitialisations à transmettre manuellement. Les liens utilisés ou expirés
        disparaissent de cette liste.
      </p>
      {content}
      {dialog}
    </section>
  );
}
