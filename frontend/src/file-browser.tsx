import { useRef, useState } from 'preact/hooks';
import { api, errorMessage, type FileEntry } from './api';
import type { FileAction } from './file-action';
import { FileDialog } from './file-dialog';
import { FileRow } from './file-row';
import { useFileList } from './use-file-list';

interface BrowserProps {
  revision: number;
  enqueue: (files: FileList, parent: string) => void;
}
export function FileBrowser({ revision, enqueue }: BrowserProps) {
  const [directory, setDirectory] = useState('');
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [filter, setFilter] = useState('');
  const [sort, setSort] = useState('name');
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [action, setFileAction] = useState<FileAction | null>(null);
  const [refresh, setRefresh] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const directoryRef = useRef(directory);
  directoryRef.current = directory;

  useFileList(directory, revision, refresh, setEntries, setLoading, setError);

  function reload() {
    setRefresh((value) => value + 1);
  }
  function open(path: string) {
    setDirectory(path);
    setEntries([]);
    setFilter('');
  }
  function handleRoot() {
    open('');
  }
  function handleParent() {
    open(directory.split('/').slice(0, -1).join('/'));
  }
  function handleAdd() {
    input.current?.click();
  }
  function handleSelect(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement && event.currentTarget.files !== null) {
      enqueue(event.currentTarget.files, directoryRef.current);
      event.currentTarget.value = '';
    }
  }
  function handleFolder() {
    setFileAction({ kind: 'folder', entry: null });
  }
  function closeDialog() {
    setFileAction(null);
  }
  function handleFilter(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) setFilter(event.currentTarget.value);
  }
  function handleSort(event: Event) {
    if (event.currentTarget instanceof HTMLSelectElement) setSort(event.currentTarget.value);
  }
  function handleDragOver(event: DragEvent) {
    event.preventDefault();
  }
  function handleDrop(event: DragEvent) {
    event.preventDefault();
    if (event.dataTransfer !== null) enqueue(event.dataTransfer.files, directory);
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
      reload();
    } catch (error: unknown) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  function handleRemove(entry: FileEntry) {
    void remove(entry);
  }

  const filtered = entries
    .filter((entry) =>
      entry.name.toLocaleLowerCase('fr-FR').includes(filter.toLocaleLowerCase('fr-FR')),
    )
    .sort((left, right) => {
      if (left.is_directory !== right.is_directory)
        return Number(right.is_directory) - Number(left.is_directory);
      if (sort === 'size') return right.size - left.size;
      if (sort === 'modified') return right.modified - left.modified;
      return left.name.localeCompare(right.name, 'fr-FR', { numeric: true });
    });
  let parentButton = null;
  if (directory !== '') parentButton = <button onClick={handleParent}>↑ Dossier parent</button>;
  let errorContent = null;
  if (error !== '')
    errorContent = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  let listing = (
    <p className="empty-state">Ce dossier est vide. Déposez vos fichiers ici pour commencer.</p>
  );
  if (loading)
    listing = (
      <p className="empty-state" role="status">
        Chargement du dossier…
      </p>
    );
  else if (filtered.length > 0)
    listing = (
      <div className="table-scroll">
        <table>
          <thead>
            <tr>
              <th>Nom</th>
              <th>Taille</th>
              <th className="file-date">Modification</th>
              <th>
                <span className="sr-only">Actions</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {filtered.map((entry) => (
              <FileRow
                key={entry.id}
                entry={entry}
                onOpen={open}
                onFileAction={setFileAction}
                onRemove={handleRemove}
                busy={busy}
              />
            ))}
          </tbody>
        </table>
      </div>
    );
  else if (filter !== '')
    listing = <p className="empty-state">Aucun fichier ne correspond à votre recherche.</p>;
  let dialog = null;
  if (action !== null)
    dialog = (
      <FileDialog action={action} directory={directory} onClose={closeDialog} onDone={reload} />
    );
  return (
    <section className="files-panel" onDragOver={handleDragOver} onDrop={handleDrop}>
      <div className="page-heading">
        <div>
          <p className="eyebrow">Votre espace personnel</p>
          <h1>Mes fichiers</h1>
        </div>
        <div className="button-row">
          <button onClick={handleFolder} disabled={busy}>
            Nouveau dossier
          </button>
          <button className="primary" onClick={handleAdd}>
            Ajouter des fichiers
          </button>
        </div>
      </div>
      <input
        ref={input}
        className="sr-only"
        type="file"
        multiple
        onChange={handleSelect}
        aria-label="Sélectionner des fichiers"
      />
      <div className="toolbar">
        <div className="breadcrumbs">
          <button className="text-button" onClick={handleRoot}>
            Mes fichiers
          </button>
          <span> / {directory}</span>
          {parentButton}
        </div>
        <button onClick={reload} disabled={loading}>
          Actualiser
        </button>
      </div>
      <div className="toolbar">
        <input
          className="search"
          type="search"
          placeholder="Filtrer ce dossier…"
          aria-label="Filtrer ce dossier"
          value={filter}
          onInput={handleFilter}
        />
        <select aria-label="Trier les fichiers" value={sort} onChange={handleSort}>
          <option value="name">Nom</option>
          <option value="size">Taille</option>
          <option value="modified">Plus récents</option>
        </select>
      </div>
      {errorContent}
      {listing}
      <p className="hint">
        Glissez des fichiers ici. Les envois sont traités un par un ; les fichiers existants ne sont
        pas écrasés.
      </p>
      {dialog}
    </section>
  );
}
