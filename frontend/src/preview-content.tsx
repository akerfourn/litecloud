import { lazy, Suspense } from 'preact/compat';
import { useEffect, useState, useErrorBoundary } from 'preact/hooks';
import { errorMessage, type FileEntry } from './api';
import { previewType } from './file-types';
import { loadPreview, type PreviewContent } from './preview-loader';
import {
  canAutoPreview,
  canManualPreview,
  MANUAL_IMAGE_LIMIT,
  MANUAL_TEXT_LIMIT,
} from './preview-policy';
import { usePreviewSettings } from './preview-settings';
import { FileSymbol } from './file-symbol';

const PdfViewer = lazy(() => import('./pdf-preview'));
const TextViewer = lazy(() => import('./text-preview'));
const MediaViewer = lazy(() => import('./media-preview'));

function PreviewLoading() {
  return (
    <div className="preview-loading" role="status">
      <span className="spinner" />
      Préparation de l’aperçu…
    </div>
  );
}

export function PreviewContentView({ entry }: { entry: FileEntry }) {
  const readerError: unknown = useErrorBoundary()[0];
  const { settings, error: settingsError } = usePreviewSettings();
  const [manual, setManual] = useState(false);
  const [content, setContent] = useState<PreviewContent | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [imageUrl, setImageUrl] = useState('');
  const [largePixels, setLargePixels] = useState(false);
  const kind = previewType(entry);
  const isMedia = kind === 'audio' || kind === 'video';
  const enabled = manual || canAutoPreview(entry, settings);
  useEffect(() => {
    if (!enabled) {
      setLoading(false);
      return;
    }
    if (kind === null || kind === 'pdf' || isMedia || content !== null) return;
    const controller = new AbortController();
    setLoading(true);
    setError('');
    let maximum = MANUAL_TEXT_LIMIT;
    if (kind === 'image') maximum = MANUAL_IMAGE_LIMIT;
    if (!manual && settings !== null) {
      if (kind === 'image') maximum = settings.image_auto_bytes;
      else maximum = settings.text_auto_bytes;
    }
    void loadPreview(
      entry,
      AbortSignal.any([controller.signal, AbortSignal.timeout(120000)]),
      maximum,
    )
      .then((result) => {
        if (!controller.signal.aborted) setContent(result);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });
    return () => controller.abort();
  }, [entry, enabled, manual, settings]);
  useEffect(() => {
    if (content?.kind !== 'image') return;
    const url = URL.createObjectURL(content.blob);
    setImageUrl(url);
    return () => URL.revokeObjectURL(url);
  }, [content]);
  function open() {
    setManual(true);
    setLargePixels(false);
    setError('');
  }
  function validateImage(event: Event) {
    if (
      !manual &&
      event.currentTarget instanceof HTMLImageElement &&
      event.currentTarget.naturalWidth * event.currentTarget.naturalHeight > 40_000_000
    ) {
      setLargePixels(true);
    }
  }
  function imageError() {
    setError('Le navigateur ne parvient pas à afficher cette image.');
  }
  if (readerError !== undefined && readerError !== null)
    return (
      <p className="error" role="alert">
        Ce lecteur n’a pas pu être chargé. Vous pouvez télécharger le fichier.
      </p>
    );
  if (error !== '')
    return (
      <p className="error" role="alert">
        {error}
      </p>
    );
  if (
    loading ||
    (kind !== null && !isMedia && settings === null && settingsError === '' && !manual)
  )
    return <PreviewLoading />;
  if (manual && (kind === 'audio' || kind === 'video'))
    return (
      <Suspense fallback={<PreviewLoading />}>
        <MediaViewer entry={entry} kind={kind} />
      </Suspense>
    );
  if (enabled && kind === 'pdf')
    return (
      <Suspense fallback={<PreviewLoading />}>
        <PdfViewer entry={entry} />
      </Suspense>
    );
  if (content?.kind === 'text')
    return (
      <Suspense fallback={<PreviewLoading />}>
        <TextViewer name={entry.name} text={content.text} />
      </Suspense>
    );
  if (imageUrl !== '' && !largePixels)
    return (
      <img
        className="preview-image"
        src={imageUrl}
        alt={entry.name}
        onLoad={validateImage}
        onError={imageError}
      />
    );
  let button = null;
  let description = 'Téléchargez ce fichier pour le consulter dans votre application habituelle.';
  if (canManualPreview(entry)) {
    description = 'Cet aperçu attend votre accord avant de charger le fichier.';
    let buttonLabel = 'Afficher l’aperçu';
    if (isMedia) {
      description = 'La lecture commence à votre demande, directement depuis votre espace privé.';
      buttonLabel = 'Lire';
    }
    if (largePixels)
      description =
        'Cette image contient beaucoup de pixels. Vous pouvez choisir de l’afficher sur cet appareil.';
    if (settingsError !== '' && !isMedia)
      description =
        'Les réglages automatiques sont indisponibles. Vous pouvez ouvrir cet aperçu manuellement.';
    button = (
      <button className="primary" onClick={open}>
        {buttonLabel}
      </button>
    );
  }
  return (
    <div className="preview-unavailable">
      <FileSymbol entry={entry} large />
      <h2>{entry.name}</h2>
      <p className="muted">{description}</p>
      {button}
    </div>
  );
}
