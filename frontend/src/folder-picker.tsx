import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';
import { isInsideSource } from './file-transfer';
import { visibleEntries } from './file-types';
import { Icon } from './icons';

interface FolderNodeProps {
  path: string;
  name: string;
  source: FileEntry;
  selected: string;
  onSelect: (directory: string) => void;
  cache: Map<string, FileEntry[]>;
}

function FolderNode({ path, name, source, selected, onSelect, cache }: FolderNodeProps) {
  useLanguage();
  const blocked = isInsideSource(source, path);
  const [expanded, setExpanded] = useState(
    !blocked && (path === '' || path === selected || selected.startsWith(`${path}/`)),
  );
  const [folders, setFolders] = useState<FileEntry[] | null>(cache.get(path) ?? null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [retry, setRetry] = useState(0);
  const [limit, setLimit] = useState(100);
  useEffect(() => {
    if (!expanded || blocked) return;
    const cached = cache.get(path);
    if (cached !== undefined) {
      setFolders(cached);
      setLoading(false);
      setError('');
      return;
    }
    const controller = new AbortController();
    setLoading(true);
    setError('');
    void api<FileEntry[]>(`/files?path=${encodeURIComponent(path)}`, { signal: controller.signal })
      .then((entries) => {
        if (controller.signal.aborted) return;
        const children = visibleEntries(entries, '', 'all', 'name').filter(
          (entry) => entry.is_directory,
        );
        cache.set(path, children);
        setFolders(children);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [expanded, path, blocked, cache, retry]);

  function toggle() {
    setExpanded((value) => !value);
  }
  function select() {
    onSelect(path);
  }
  function reload() {
    setRetry((value) => value + 1);
  }
  function more() {
    setLimit((value) => value + 100);
  }
  let children = null;
  if (expanded && !blocked) {
    let contents = null;
    if (loading)
      contents = (
        <li className="folder-tree-status" role="status">
          {translate('Loading…', 'Chargement…')}
        </li>
      );
    else if (error !== '')
      contents = (
        <li className="folder-tree-status">
          <p className="error" role="alert">
            {error}
          </p>
          <button type="button" onClick={reload}>
            {translate('Try again', 'Réessayer')}
          </button>
        </li>
      );
    else if (folders !== null && folders.length === 0)
      contents = (
        <li className="folder-tree-status">{translate('No subfolders', 'Aucun sous-dossier')}</li>
      );
    else if (folders !== null)
      contents = folders
        .slice(0, limit)
        .map((folder) => (
          <FolderNode
            key={folder.path}
            path={folder.path}
            name={folder.name}
            source={source}
            selected={selected}
            onSelect={onSelect}
            cache={cache}
          />
        ));
    let next = null;
    if (folders !== null && folders.length > limit)
      next = (
        <li>
          <button type="button" onClick={more}>
            {translate('Show more', 'Afficher la suite')}
          </button>
        </li>
      );
    children = (
      <ul aria-label={translate(`Subfolders of ${name}`, `Sous-dossiers de ${name}`)}>
        {contents}
        {next}
      </ul>
    );
  }
  return (
    <li>
      <div className="folder-tree-row">
        <button
          type="button"
          className="folder-tree-toggle"
          onClick={toggle}
          disabled={blocked}
          aria-expanded={expanded}
          aria-label={translate(`Subfolders of ${name}`, `Sous-dossiers de ${name}`)}
        >
          <Icon name="chevron" />
        </button>
        <button
          type="button"
          className="folder-tree-choice"
          onClick={select}
          disabled={blocked}
          aria-pressed={selected === path}
          title={path || translate('My files', 'Mes fichiers')}
        >
          <Icon name="folder" />
          <span>{name}</span>
          <Icon name="check" className="folder-tree-check" />
        </button>
      </div>
      {children}
    </li>
  );
}

export function FolderPicker({
  source,
  selected,
  onSelect,
}: {
  source: FileEntry;
  selected: string;
  onSelect: (directory: string) => void;
}) {
  useLanguage();
  const cache = useRef(new Map<string, FileEntry[]>());
  return (
    <div className="folder-picker">
      <ul
        className="folder-tree"
        aria-label={translate('Destination folders', 'Dossiers de destination')}
      >
        <FolderNode
          path=""
          name={translate('My files', 'Mes fichiers')}
          source={source}
          selected={selected}
          onSelect={onSelect}
          cache={cache.current}
        />
      </ul>
    </div>
  );
}
