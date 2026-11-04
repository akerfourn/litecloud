import { useEffect, useRef, useState } from 'preact/hooks';
import { errorMessage, formatSize, type FileEntry } from './api';
import { contentUrl, previewType } from './file-types';
import { FileSymbol } from './file-symbol';
import { Icon } from './icons';
import { loadPreview } from './preview-loader';

export function FilePreview({ entry, onClose }: { entry: FileEntry; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [imageUrl, setImageUrl] = useState('');
  const [text, setText] = useState<string | null>(null);
  const [loading, setLoading] = useState(previewType(entry) !== null);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
    const controller = new AbortController();
    let objectUrl = '';
    if (previewType(entry) !== null) {
      void loadPreview(entry, AbortSignal.any([controller.signal, AbortSignal.timeout(30000)]))
        .then((preview) => {
          if (controller.signal.aborted) return;
          if (preview.kind === 'image') {
            objectUrl = URL.createObjectURL(preview.blob);
            setImageUrl(objectUrl);
          } else setText(preview.text);
        })
        .catch((error: unknown) => {
          if (!controller.signal.aborted) setError(errorMessage(error));
        })
        .finally(() => {
          if (!controller.signal.aborted) setLoading(false);
        });
    }
    return () => {
      controller.abort();
      if (objectUrl !== '') URL.revokeObjectURL(objectUrl);
    };
  }, [entry]);
  function validateImage(event: Event) {
    if (
      event.currentTarget instanceof HTMLImageElement &&
      event.currentTarget.naturalWidth * event.currentTarget.naturalHeight > 40_000_000
    )
      setError(
        'Cette image est trop grande pour un aperçu confortable. Téléchargez-la pour la consulter.',
      );
  }
  function imageError() {
    setError('Le navigateur ne parvient pas à afficher cette image.');
  }
  let content = (
    <div className="preview-unavailable">
      <FileSymbol entry={entry} large />
      <h2>{entry.name}</h2>
      <p className="muted">
        Téléchargez ce fichier pour le consulter dans votre application habituelle.
      </p>
    </div>
  );
  if (loading)
    content = (
      <div className="preview-loading" role="status">
        <span className="spinner" />
        Préparation de l'aperçu…
      </div>
    );
  else if (error !== '')
    content = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  else if (imageUrl !== '')
    content = (
      <img
        className="preview-image"
        src={imageUrl}
        alt={entry.name}
        onLoad={validateImage}
        onError={imageError}
      />
    );
  else if (text !== null) content = <pre className="preview-text">{text}</pre>;
  return (
    <dialog
      className="preview-dialog"
      ref={dialog}
      onCancel={onClose}
      aria-labelledby="preview-title"
    >
      <div className="preview-header">
        <div>
          <h2 id="preview-title">{entry.name}</h2>
          <span className="muted">
            {formatSize(entry.size)} · {new Date(entry.modified * 1000).toLocaleDateString('fr-FR')}
          </span>
        </div>
        <button className="icon-button" onClick={onClose} aria-label="Fermer l'aperçu">
          <Icon name="close" />
        </button>
      </div>
      <div className="preview-content">{content}</div>
      <div className="preview-footer">
        <span>Un aperçu, juste pour vous.</span>
        <a className="button primary" href={contentUrl(entry.path)} download={entry.name}>
          <Icon name="download" />
          Télécharger
        </a>
      </div>
    </dialog>
  );
}
