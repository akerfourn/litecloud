import { translate, useLanguage } from './language';
import type { FileEntry } from './api';
import type { FileAction } from './file-action';
import { Icon } from './icons';

export function FileShareBadge({
  entry,
  onAction,
}: {
  entry: FileEntry;
  onAction: (action: FileAction) => void;
}) {
  useLanguage();
  function open() {
    onAction({ kind: 'share', entry });
  }
  if (entry.is_directory || entry.shared !== true) return null;
  return (
    <button
      className="icon-button file-share-badge"
      onClick={open}
      title={translate('Active or scheduled public link', 'Lien public actif ou programmé')}
      aria-label={translate(
        `Manage shares for ${entry.name}`,
        `Gérer les partages de ${entry.name}`,
      )}
    >
      <Icon name="share" />
    </button>
  );
}
