import { locale, translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import { formatSize, type FileEntry } from './api';
import type { FileAction } from './file-action';
import { contentUrl, previewType } from './file-types';
import { Icon } from './icons';
import { FileActions } from './file-actions';
import { galleryNeighbor } from './preview-policy';
import { PreviewContentView } from './preview-content';
import { PreviewDeleteDialog } from './preview-delete-dialog';
import './preview.css';

interface FilePreviewProps {
  entry: FileEntry;
  entries: FileEntry[];
  onClose: () => void;
  onNavigate: (entry: FileEntry) => void;
  onAction: (action: FileAction) => void;
  onDeleted: (entry: FileEntry) => void;
}

export function FilePreview({
  entry,
  entries,
  onClose,
  onNavigate,
  onAction,
  onDeleted,
}: FilePreviewProps) {
  useLanguage();
  const dialog = useRef<HTMLDialogElement>(null);
  const [deleting, setDeleting] = useState(false);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  const files = entries.filter((item) => !item.is_directory);
  const position = files.findIndex((item) => item.id === entry.id && item.path === entry.path);
  const previous = galleryNeighbor(entries, entry, -1);
  const next = galleryNeighbor(entries, entry, 1);
  function goPrevious() {
    if (previous !== null) onNavigate(previous);
  }
  function goNext() {
    if (next !== null) onNavigate(next);
  }
  function askDelete() {
    setDeleting(true);
  }
  function cancelDelete() {
    setDeleting(false);
  }
  function deleted(entry: FileEntry) {
    setDeleting(false);
    onDeleted(entry);
  }
  function navigate(event: KeyboardEvent) {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
    if (
      event.target instanceof Element &&
      event.target.closest(
        'input, textarea, select, .pdf-preview, .text-preview, .media-preview, .file-actions[open]',
      ) !== null
    )
      return;
    if (event.key === 'ArrowLeft' && previous !== null) {
      event.preventDefault();
      goPrevious();
    }
    if (event.key === 'ArrowRight' && next !== null) {
      event.preventDefault();
      goNext();
    }
  }
  let confirmation = null;
  if (deleting)
    confirmation = <PreviewDeleteDialog entry={entry} onClose={cancelDelete} onDeleted={deleted} />;
  return (
    <>
      <dialog
        className="preview-dialog"
        ref={dialog}
        onCancel={onClose}
        onKeyDown={navigate}
        aria-labelledby="preview-title"
      >
        <div className="preview-header">
          <div>
            <h2 id="preview-title" title={entry.name}>
              {entry.name}
            </h2>
            <span className="muted">
              {formatSize(entry.size)} ·{' '}
              {new Date(entry.modified * 1000).toLocaleDateString(locale())}
            </span>
          </div>
          <div className="preview-header-actions">
            <FileActions
              entry={entry}
              busy={false}
              onAction={onAction}
              onRemove={askDelete}
              vertical
            />
            <button
              className="icon-button preview-close"
              onClick={onClose}
              aria-label={translate('Close preview', 'Fermer l’aperçu')}
              autoFocus
            >
              <Icon name="close" />
            </button>
          </div>
        </div>
        <div className="preview-stage" data-kind={previewType(entry)}>
          <button
            className="icon-button preview-previous"
            onClick={goPrevious}
            disabled={previous === null}
            aria-label={translate('Previous file', 'Fichier précédent')}
          >
            <Icon name="chevron-left" />
          </button>
          <div className="preview-content">
            <PreviewContentView key={`${entry.id}:${entry.path}:${entry.etag}`} entry={entry} />
          </div>
          <button
            className="icon-button preview-next"
            onClick={goNext}
            disabled={next === null}
            aria-label={translate('Next file', 'Fichier suivant')}
          >
            <Icon name="chevron" />
          </button>
        </div>
        <div className="preview-footer">
          <span aria-live="polite">
            {position + 1} / {files.length}
            {translate(' · In list order', ' · Dans l’ordre de votre liste')}
          </span>
          <a className="button primary" href={contentUrl(entry.path)} download={entry.name}>
            <Icon name="download" />
            {translate('Download', 'Télécharger')}
          </a>
        </div>
      </dialog>
      {confirmation}
    </>
  );
}
