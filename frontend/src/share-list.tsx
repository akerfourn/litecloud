import { translate, useLanguage } from './language';
import { useRef, useState } from 'preact/hooks';
import { Icon } from './icons';
import { shareDateLabel, shareStatus, type ShareLink } from './shares';

export function ShareList({
  shares,
  onEdit,
  onRevoke,
}: {
  shares: ShareLink[];
  onEdit: (share: ShareLink) => void;
  onRevoke: (share: ShareLink) => void;
}) {
  useLanguage();
  return (
    <ul className="share-list" aria-label={translate('Share links', 'Liens de partage')}>
      {shares.map((share) => (
        <ShareRow key={share.id} share={share} onEdit={onEdit} onRevoke={onRevoke} />
      ))}
    </ul>
  );
}

function ShareRow({
  share,
  onEdit,
  onRevoke,
}: {
  share: ShareLink;
  onEdit: (share: ShareLink) => void;
  onRevoke: (share: ShareLink) => void;
}) {
  useLanguage();
  function edit() {
    onEdit(share);
  }
  function revoke() {
    onRevoke(share);
  }
  let protection = <span>{translate('No password', 'Sans mot de passe')}</span>;
  if (share.password_protected)
    protection = (
      <span>
        <Icon name="lock" />
        {translate(' Protected', ' Protégé')}
      </span>
    );
  let suspension = null;
  if (share.status === 'suspended')
    suspension = (
      <p className="hint">
        {translate(
          'This link is suspended during a file operation. After the operation, refresh the list. If it remains suspended, revoke it and create a new link.',
          "Ce partage est suspendu pendant une opération sur le fichier. Si l'opération est terminée, actualisez la liste. S'il reste suspendu, révoquez ce lien et créez-en un nouveau.",
        )}
      </p>
    );
  return (
    <li className="share-row">
      <div className="share-row-heading">
        <div>
          <strong>{share.name}</strong>
          <p className="hint share-path">{share.path}</p>
        </div>
        <span className="share-status" data-status={share.status}>
          {shareStatus(share)}
        </span>
      </div>
      <div className="share-details">
        {protection}
        <span>
          {translate('Starts: ', 'Début : ')}
          {shareDateLabel(share.starts_at, translate('immediately', 'immédiat'))}
        </span>
        <span>
          {translate('Ends: ', 'Fin : ')}
          {shareDateLabel(share.expires_at, translate('no expiry', 'sans expiration'))}
        </span>
      </div>
      <ShareLinkField share={share} />
      {suspension}
      <div className="button-row">
        <button
          onClick={edit}
          aria-label={translate(
            `Edit share for ${share.name}`,
            `Modifier le partage de ${share.name}`,
          )}
        >
          <Icon name="rename" />
          {translate('Edit', 'Modifier')}
        </button>
        <button
          className="danger-text"
          onClick={revoke}
          aria-label={translate(
            `Revoke share for ${share.name}`,
            `Révoquer le partage de ${share.name}`,
          )}
        >
          <Icon name="close" />
          {translate('Revoke', 'Révoquer')}
        </button>
      </div>
    </li>
  );
}

function ShareLinkField({ share }: { share: ShareLink }) {
  useLanguage();
  const input = useRef<HTMLInputElement>(null);
  const [message, setMessage] = useState('');
  async function copy() {
    try {
      await navigator.clipboard.writeText(share.url);
      setMessage(translate('Link copied.', 'Lien copié.'));
    } catch {
      input.current?.focus();
      input.current?.select();
      setMessage(translate('Copy the selected link.', 'Copiez le lien sélectionné.'));
    }
  }
  function click() {
    void copy();
  }
  return (
    <div>
      <div className="share-link-field">
        <input
          ref={input}
          aria-label={translate(`Share link for ${share.name}`, `Lien de partage de ${share.name}`)}
          value={share.url}
          readOnly
        />
        <button
          className="icon-button"
          onClick={click}
          aria-label={translate(`Copy link for ${share.name}`, `Copier le lien de ${share.name}`)}
          title={translate('Copy link', 'Copier le lien')}
        >
          <Icon name="copy" />
        </button>
      </div>
      <span className="share-copy-status hint" role="status">
        {message}
      </span>
    </div>
  );
}
