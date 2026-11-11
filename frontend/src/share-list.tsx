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
  return (
    <ul className="share-list" aria-label="Liens de partage">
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
  function edit() {
    onEdit(share);
  }
  function revoke() {
    onRevoke(share);
  }
  let protection = <span>Sans mot de passe</span>;
  if (share.password_protected)
    protection = (
      <span>
        <Icon name="lock" /> Protégé
      </span>
    );
  let suspension = null;
  if (share.status === 'suspended')
    suspension = (
      <p className="hint">
        Ce partage est suspendu pendant une opération sur le fichier. Si l'opération est terminée,
        actualisez la liste. S'il reste suspendu, révoquez ce lien et créez-en un nouveau.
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
        <span>Début : {shareDateLabel(share.starts_at, 'immédiat')}</span>
        <span>Fin : {shareDateLabel(share.expires_at, 'sans expiration')}</span>
      </div>
      <ShareLinkField share={share} />
      {suspension}
      <div className="button-row">
        <button onClick={edit} aria-label={`Modifier le partage de ${share.name}`}>
          <Icon name="rename" />
          Modifier
        </button>
        <button
          className="danger-text"
          onClick={revoke}
          aria-label={`Révoquer le partage de ${share.name}`}
        >
          <Icon name="close" />
          Révoquer
        </button>
      </div>
    </li>
  );
}

function ShareLinkField({ share }: { share: ShareLink }) {
  const input = useRef<HTMLInputElement>(null);
  const [message, setMessage] = useState('');
  async function copy() {
    try {
      await navigator.clipboard.writeText(share.url);
      setMessage('Lien copié.');
    } catch {
      input.current?.focus();
      input.current?.select();
      setMessage('Copiez le lien sélectionné.');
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
          aria-label={`Lien de partage de ${share.name}`}
          value={share.url}
          readOnly
        />
        <button
          className="icon-button"
          onClick={click}
          aria-label={`Copier le lien de ${share.name}`}
          title="Copier le lien"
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
