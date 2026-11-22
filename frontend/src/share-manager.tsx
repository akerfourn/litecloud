import { translate, useLanguage } from './language';
import { useEffect, useRef } from 'preact/hooks';
import type { FileEntry } from './api';
import { Icon } from './icons';
import { ShareCollection } from './share-collection';

export default function ShareManager({
  entry,
  onClose,
  onChanged,
}: {
  entry: FileEntry;
  onClose: () => void;
  onChanged: () => void;
}) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  return (
    <dialog
      className="share-manager"
      ref={dialog}
      onCancel={onClose}
      aria-labelledby="share-manager-title"
    >
      <div className="share-manager-heading">
        <div className="transfer-heading">
          <span className="dialog-emblem">
            <Icon name="share" />
          </span>
          <div>
            <h2 id="share-manager-title">{translate('Share by link', 'Partager par lien')}</h2>
            <p>{entry.name}</p>
          </div>
        </div>
        <button
          className="icon-button"
          onClick={onClose}
          aria-label={translate('Close shares', 'Fermer les partages')}
          autoFocus
        >
          <Icon name="close" />
        </button>
      </div>
      <p className="hint">
        {translate(
          'Each link has its own validity period and protection. You can revoke it at any time.',
          'Chaque lien possède ses propres dates et sa protection. Vous pouvez le révoquer à tout moment.',
        )}
      </p>
      <ShareCollection entry={entry} onChanged={onChanged} />
    </dialog>
  );
}
