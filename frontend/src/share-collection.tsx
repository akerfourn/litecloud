import { translate, useLanguage } from './language';
import { useEffect, useState } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';
import { Icon } from './icons';
import { RefreshButton } from './refresh-button';
import { ShareEditDialog } from './share-edit-dialog';
import { ShareRevokeDialog } from './share-revoke-dialog';
import { ShareList } from './share-list';
import type { ShareLink } from './shares';
import './shares.css';

export function ShareCollection({
  entry,
  onChanged,
}: {
  entry: FileEntry | null;
  onChanged?: () => void;
}) {
  useLanguage();
  const [shares, setShares] = useState<ShareLink[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [revision, setRevision] = useState(0);
  const [editing, setEditing] = useState<ShareLink | null | undefined>(undefined);
  const [revoking, setRevoking] = useState<ShareLink | null>(null);
  const path = entry?.path;
  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError('');
    let url = '/shares';
    if (path !== undefined) url += `?path=${encodeURIComponent(path)}`;
    void api<ShareLink[]>(url, { signal: controller.signal })
      .then((links) => {
        if (!controller.signal.aborted) setShares(links);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [path, revision]);
  function reload() {
    setRevision((value) => value + 1);
  }
  function create() {
    setEditing(null);
  }
  function closeEdit() {
    setEditing(undefined);
  }
  function closeRevoke() {
    setRevoking(null);
  }
  function saved(share: ShareLink) {
    setShares((current) => [share, ...current.filter((item) => item.id !== share.id)]);
    closeEdit();
    onChanged?.();
  }
  function revoked(id: number) {
    setShares((current) => current.filter((item) => item.id !== id));
    closeRevoke();
    onChanged?.();
  }
  let createButton = null;
  if (entry !== null)
    createButton = (
      <button className="primary" onClick={create} disabled={loading}>
        <Icon name="plus" />
        {translate('Create a link', 'Créer un lien')}
      </button>
    );
  let feedback = null;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let content = (
    <p className="share-empty muted">
      {translate('No share links yet.', 'Aucun lien de partage pour le moment.')}
    </p>
  );
  if (loading && shares.length === 0)
    content = (
      <p role="status">
        <span className="spinner" />
        {translate(' Loading shares…', ' Chargement des partages…')}
      </p>
    );
  else if (error !== '' && shares.length === 0) content = <></>;
  else if (shares.length > 0)
    content = <ShareList shares={shares} onEdit={setEditing} onRevoke={setRevoking} />;
  let editDialog = null;
  if (editing !== undefined)
    editDialog = (
      <ShareEditDialog entry={entry} share={editing} onClose={closeEdit} onSaved={saved} />
    );
  let revokeDialog = null;
  if (revoking !== null)
    revokeDialog = <ShareRevokeDialog share={revoking} onClose={closeRevoke} onRevoked={revoked} />;
  return (
    <div className="share-collection">
      <div className="share-collection-toolbar">
        {createButton}
        <RefreshButton
          label={translate('Refresh shares', 'Actualiser les partages')}
          loading={loading}
          onRefresh={reload}
        />
      </div>
      {feedback}
      {content}
      {editDialog}
      {revokeDialog}
    </div>
  );
}
