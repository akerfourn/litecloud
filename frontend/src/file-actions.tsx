import { translate, useLanguage } from './language';
import { useEffect, useRef } from 'preact/hooks';
import type { FileEntry } from './api';
import type { FileAction } from './file-action';
import { contentUrl } from './file-types';
import { Icon } from './icons';

export interface FileActionsProps {
  entry: FileEntry;
  busy: boolean;
  onAction: (action: FileAction) => void;
  onRemove: (entry: FileEntry) => void;
}

export function FileActions({
  entry,
  busy,
  onAction,
  onRemove,
  vertical = false,
}: FileActionsProps & { vertical?: boolean }) {
  useLanguage();
  const menu = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    function outside(event: PointerEvent) {
      if (
        menu.current?.open === true &&
        event.target instanceof Node &&
        !menu.current.contains(event.target)
      )
        menu.current.open = false;
    }
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, []);
  function close() {
    if (menu.current !== null) menu.current.open = false;
  }
  function rename() {
    close();
    onAction({ kind: 'rename', entry });
  }
  function move() {
    close();
    onAction({ kind: 'move', entry });
  }
  function copy() {
    close();
    onAction({ kind: 'copy', entry });
  }
  function remove() {
    close();
    onRemove(entry);
  }
  function share() {
    close();
    onAction({ kind: 'share', entry });
  }
  function escape(event: KeyboardEvent) {
    if (event.key === 'Escape' && menu.current?.open === true) {
      event.preventDefault();
      event.stopPropagation();
      close();
      menu.current?.querySelector('summary')?.focus();
    }
  }
  let download = null;
  let sharing = null;
  if (!entry.is_directory)
    sharing = (
      <button onClick={share} disabled={busy}>
        <Icon name="share" />
        {translate('Share by link', 'Partager par lien')}
      </button>
    );
  let icon: 'more' | 'more-vertical' = 'more';
  if (vertical) icon = 'more-vertical';
  if (!entry.is_directory)
    download = (
      <a href={contentUrl(entry.path)} download={entry.name} onClick={close}>
        <Icon name="download" />
        {translate('Download', 'Télécharger')}
      </a>
    );
  return (
    <details className="file-actions" ref={menu} onKeyDown={escape}>
      <summary
        className="icon-button"
        aria-label={translate(`Actions for ${entry.name}`, `Actions pour ${entry.name}`)}
        title="Actions"
      >
        <Icon name={icon} />
      </summary>
      <div className="action-menu">
        {sharing}
        {download}
        <button onClick={rename} disabled={busy}>
          <Icon name="rename" />
          {translate('Rename', 'Renommer')}
        </button>
        <button onClick={move} disabled={busy}>
          <Icon name="move" />
          {translate('Move', 'Déplacer')}
        </button>
        <button onClick={copy} disabled={busy}>
          <Icon name="copy" />
          {translate('Copy', 'Copier')}
        </button>
        <button className="danger-text" onClick={remove} disabled={busy}>
          <Icon name="trash" />
          {translate('Move to trash', 'Mettre à la corbeille')}
        </button>
      </div>
    </details>
  );
}
