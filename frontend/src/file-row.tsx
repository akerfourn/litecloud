import { formatSize, type FileEntry } from './api';
import type { FileAction } from './file-action';

interface RowProps {
  entry: FileEntry;
  onOpen: (path: string) => void;
  onFileAction: (action: FileAction) => void;
  onRemove: (entry: FileEntry) => void;
  busy: boolean;
}

export function FileRow({ entry, onOpen, onFileAction, onRemove, busy }: RowProps) {
  function handleOpen() {
    onOpen(entry.path);
  }
  function handleRename() {
    onFileAction({ kind: 'rename', entry });
  }
  function handleMove() {
    onFileAction({ kind: 'move', entry });
  }
  function handleCopy() {
    onFileAction({ kind: 'copy', entry });
  }
  function handleRemove() {
    onRemove(entry);
  }
  let content = (
    <a
      className="file-name"
      href={`/api/v1/content?path=${encodeURIComponent(entry.path)}`}
      download
    >
      {entry.name}
    </a>
  );
  let size = formatSize(entry.size);
  let icon = '↧';
  if (entry.is_directory) {
    content = (
      <button className="file-name text-button" onClick={handleOpen}>
        {entry.name}
      </button>
    );
    size = 'Dossier';
    icon = '▱';
  }
  return (
    <tr>
      <td>
        <div className="file-label">
          <span className="file-icon" aria-hidden="true">
            {icon}
          </span>
          {content}
        </div>
      </td>
      <td className="file-size">{size}</td>
      <td className="file-date">{new Date(entry.modified * 1000).toLocaleDateString('fr-FR')}</td>
      <td>
        <div className="row-actions">
          <button
            onClick={handleRename}
            disabled={busy}
            title="Renommer"
            aria-label={`Renommer ${entry.name}`}
          >
            Nom
          </button>
          <button
            onClick={handleMove}
            disabled={busy}
            title="Déplacer"
            aria-label={`Déplacer ${entry.name}`}
          >
            Déplacer
          </button>
          <button
            onClick={handleCopy}
            disabled={busy}
            title="Copier"
            aria-label={`Copier ${entry.name}`}
          >
            Copier
          </button>
          <button
            onClick={handleRemove}
            disabled={busy}
            title="Mettre à la corbeille"
            aria-label={`Mettre ${entry.name} à la corbeille`}
          >
            Corbeille
          </button>
        </div>
      </td>
    </tr>
  );
}
