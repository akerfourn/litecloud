import { translate, useLanguage } from './language';
import { useMemo, useRef, useState } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';
import type { FileAction } from './file-action';
import { FileDialog } from './file-dialog';
import { FilePreview } from './file-preview';
import { FileListing } from './file-listing';
import { FileCategories, FileToolbar } from './file-toolbar';
import { visibleEntries, type FileCategory, type FileSort } from './file-types';
import { Icon } from './icons';
import { useFileView } from './preferences';
import { useFileList } from './use-file-list';
import { FileWelcome } from './file-welcome';
import { useFileDrop } from './use-file-drop';
import { useFileMove } from './use-file-move';
import { TransferDialog } from './transfer-dialog';
import { parentPath } from './file-transfer';
import { galleryNeighbor } from './preview-policy';
import { lazy, Suspense } from 'preact/compat';

const ShareManager = lazy(() => import('./share-manager'));

interface BrowserProps {
  revision: number;
  directory: string;
  onDirectory: (path: string) => void;
  onChanged: () => void;
  enqueue: (files: FileList, parent: string) => void;
}

export function FileBrowser({
  revision,
  directory,
  onDirectory,
  onChanged,
  enqueue,
}: BrowserProps) {
  useLanguage();
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<FileCategory>('all');
  const [sort, setSort] = useState<FileSort>('name');
  const [view, setView] = useFileView();
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [action, setAction] = useState<FileAction | null>(null);
  const [inspected, setInspected] = useState<FileEntry | null>(null);
  const [refresh, setRefresh] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  function dropped(files: FileList) {
    enqueue(files, directory);
  }
  const dropZone = useFileDrop(dropped, setError);
  function move(entry: FileEntry, destination: string) {
    setAction({ kind: 'move', entry, destination });
  }
  const drag = useFileMove(busy || action !== null || inspected !== null, move);
  useFileList(directory, revision, refresh, setEntries, setLoading, setError);
  const filtered = useMemo(
    () => visibleEntries(entries, query, category, sort),
    [entries, query, category, sort],
  );
  function reload() {
    setRefresh((value) => value + 1);
  }
  function changed() {
    setInspected(null);
    reload();
    onChanged();
  }
  function open(path: string) {
    if (path === directory) return;
    onDirectory(path);
    setEntries([]);
    setQuery('');
    setCategory('all');
  }
  function upload() {
    input.current?.click();
  }
  function selected(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement && event.currentTarget.files !== null) {
      enqueue(event.currentTarget.files, directory);
      event.currentTarget.value = '';
    }
  }
  function folder() {
    setAction({ kind: 'folder', entry: null });
  }
  function closeAction() {
    setAction(null);
  }
  function closePreview() {
    setInspected(null);
  }
  function previewDeleted(entry: FileEntry) {
    const neighbor = galleryNeighbor(filtered, entry, 1) ?? galleryNeighbor(filtered, entry, -1);
    setEntries((entries) => entries.filter((item) => item.id !== entry.id));
    reload();
    onChanged();
    setInspected(neighbor);
  }
  async function remove(entry: FileEntry) {
    setBusy(true);
    setError('');
    try {
      await api('/trash', {
        method: 'POST',
        body: JSON.stringify({ path: entry.path }),
        headers: { 'If-Match': `"${entry.etag}"` },
      });
      changed();
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  function removeEntry(entry: FileEntry) {
    void remove(entry);
  }
  let welcome = null;
  if (directory === '') welcome = <FileWelcome />;
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let dialog = null;
  if (action !== null) {
    if (action.kind === 'share')
      dialog = (
        <Suspense
          fallback={<p role="status">{translate('Loading shares…', 'Chargement des partages…')}</p>}
        >
          <ShareManager entry={action.entry} onClose={closeAction} onChanged={reload} />
        </Suspense>
      );
    else if (action.kind === 'move' || action.kind === 'copy')
      dialog = (
        <TransferDialog
          entry={action.entry}
          operation={action.kind}
          directory={action.destination ?? parentPath(action.entry.path)}
          onClose={closeAction}
          onDone={changed}
        />
      );
    else if (action.kind === 'folder' || action.kind === 'rename')
      dialog = (
        <FileDialog action={action} directory={directory} onClose={closeAction} onDone={changed} />
      );
  }
  let preview = null;
  if (inspected !== null)
    preview = (
      <FilePreview
        entry={inspected}
        entries={filtered}
        onClose={closePreview}
        onNavigate={setInspected}
        onAction={setAction}
        onDeleted={previewDeleted}
      />
    );
  let dragOverlay = null;
  if (dropZone.dragging)
    dragOverlay = (
      <div className="drop-overlay">
        <Icon name="upload" />
        <strong>{translate('Add files here.', 'Un peu de place par ici.')}</strong>
        <span>
          {translate(
            'Release to upload your files to this folder.',
            'Relâchez pour ajouter vos fichiers à ce dossier.',
          )}
        </span>
      </div>
    );
  return (
    <section
      className="files-panel"
      onDragOver={dropZone.dragOver}
      onDragEnter={dropZone.dragEnter}
      onDragLeave={dropZone.dragLeave}
      onDrop={dropZone.drop}
    >
      {welcome}
      <div className="page-heading">
        <div>
          <p className="eyebrow">{translate('YOUR WORKSPACE', 'BIEN CHEZ VOUS')}</p>
          <h1>
            {translate('My files', 'Mes fichiers')}
            <span className="heading-dot">.</span>
          </h1>
        </div>
        <div className="button-row">
          <button onClick={folder} disabled={busy}>
            <Icon name="plus" />
            {translate('New folder', 'Nouveau dossier')}
          </button>
          <button className="primary" onClick={upload}>
            <Icon name="upload" />
            {translate('Add files', 'Ajouter des fichiers')}
          </button>
        </div>
      </div>
      <input
        ref={input}
        className="sr-only"
        type="file"
        multiple
        onChange={selected}
        aria-label={translate('Select files', 'Sélectionner des fichiers')}
      />
      <FileCategories entries={entries} selected={category} onSelect={setCategory} />
      <FileToolbar
        directory={directory}
        query={query}
        sort={sort}
        view={view}
        loading={loading}
        onOpen={open}
        onQuery={setQuery}
        onSort={setSort}
        onView={setView}
        onRefresh={reload}
        drag={drag}
      />
      {errorContent}
      <FileListing
        entries={filtered}
        view={view}
        loading={loading}
        hasFilter={query !== '' || category !== 'all'}
        hasError={error !== ''}
        onUpload={upload}
        onOpen={open}
        onInspect={setInspected}
        onAction={setAction}
        onRemove={removeEntry}
        busy={busy}
        drag={drag}
      />
      <p className="folder-hint">
        <Icon name="upload" />
        {translate(
          'Drag files from your computer to upload, or onto a folder to move them.',
          'Glissez depuis votre ordinateur pour ajouter, ou sur un dossier pour déplacer.',
        )}
      </p>
      {dragOverlay}
      {dialog}
      {preview}
    </section>
  );
}
