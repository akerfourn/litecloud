import { translate, useLanguage } from './language';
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
import type { PreviewSource } from './preview-source';

const PdfViewer = lazy(() => import('./pdf-preview'));
const TextViewer = lazy(() => import('./text-preview'));
const MediaViewer = lazy(() => import('./media-preview'));

function PreviewLoading() {
  useLanguage();
  return (
    <div className="preview-loading" role="status">
      <span className="spinner" aria-hidden="true" />
      {translate('Loading preview…', 'Chargement de l’aperçu…')}
    </div>
  );
}

interface PreviewImageProps {
  blob: Blob;
  name: string;
  onLoad: (event: Event) => void;
  onError: () => void;
}

function PreviewImage({ blob, name, onLoad, onError }: PreviewImageProps) {
  useLanguage();
  const [url, setUrl] = useState('');
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const url = URL.createObjectURL(blob);
    setReady(false);
    setUrl(url);
    return () => URL.revokeObjectURL(url);
  }, [blob]);
  function loaded(event: Event) {
    onLoad(event);
    setReady(true);
  }
  let image = null;
  if (url !== '')
    image = (
      <img
        className="preview-image"
        src={url}
        alt={name}
        data-ready={ready}
        onLoad={loaded}
        onError={onError}
      />
    );
  let loading = null;
  if (!ready) loading = <PreviewLoading />;
  return (
    <div className="preview-image-frame" aria-busy={!ready}>
      {image}
      {loading}
    </div>
  );
}

export function PreviewContentView({
  entry,
  source,
}: {
  entry: FileEntry;
  source?: PreviewSource;
}) {
  useLanguage();
  const readerError: unknown = useErrorBoundary()[0];
  const { settings, error: settingsError } = usePreviewSettings();
  const [manual, setManual] = useState(false);
  const [content, setContent] = useState<PreviewContent | null>(null);
  const [error, setError] = useState('');
  const [largePixels, setLargePixels] = useState(false);
  const kind = previewType(entry);
  const isMedia = kind === 'audio' || kind === 'video';
  const isBuffered = kind === 'image' || kind === 'text';
  const enabled = manual || canAutoPreview(entry, settings);
  useEffect(() => {
    if (!enabled || !isBuffered || content !== null) return;
    const controller = new AbortController();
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
      source,
    )
      .then((result) => {
        if (!controller.signal.aborted) setContent(result);
      })
      .catch((reason: unknown) => {
        if (!controller.signal.aborted) setError(errorMessage(reason));
      });
    return () => controller.abort();
  }, [entry, enabled, manual, settings, source]);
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
    setError(
      translate(
        'Your browser cannot display this image.',
        'Le navigateur ne parvient pas à afficher cette image.',
      ),
    );
  }
  if (readerError !== undefined && readerError !== null)
    return (
      <p className="error" role="alert">
        {translate(
          'The viewer could not load. You can download the file.',
          'Ce lecteur n’a pas pu être chargé. Vous pouvez télécharger le fichier.',
        )}
      </p>
    );
  if (error !== '')
    return (
      <p className="error" role="alert">
        {error}
      </p>
    );
  if (
    (enabled && isBuffered && content === null) ||
    (kind !== null && !isMedia && settings === null && settingsError === '' && !manual)
  )
    return <PreviewLoading />;
  if (manual && (kind === 'audio' || kind === 'video'))
    return (
      <Suspense fallback={<PreviewLoading />}>
        <MediaViewer entry={entry} kind={kind} source={source} />
      </Suspense>
    );
  if (enabled && kind === 'pdf')
    return (
      <Suspense fallback={<PreviewLoading />}>
        <PdfViewer entry={entry} source={source} />
      </Suspense>
    );
  if (content?.kind === 'text')
    return (
      <Suspense fallback={<PreviewLoading />}>
        <TextViewer name={entry.name} text={content.text} />
      </Suspense>
    );
  if (content?.kind === 'image' && !largePixels)
    return (
      <PreviewImage
        blob={content.blob}
        name={entry.name}
        onLoad={validateImage}
        onError={imageError}
      />
    );
  let button = null;
  let description = translate(
    'Download this file to open it in your preferred app.',
    'Téléchargez ce fichier pour le consulter dans votre application habituelle.',
  );
  if (canManualPreview(entry)) {
    description = translate(
      'Open the preview to load the file.',
      'Cet aperçu attend votre accord avant de charger le fichier.',
    );
    let buttonLabel = translate('Open preview', 'Afficher l’aperçu');
    if (isMedia) {
      description = translate(
        'Select Play to load the file.',
        'La lecture commence à votre demande.',
      );
      buttonLabel = translate('Play', 'Lire');
    }
    if (largePixels)
      description = translate(
        'This image contains many pixels. You can choose to display it on this device.',
        'Cette image contient beaucoup de pixels. Vous pouvez choisir de l’afficher sur cet appareil.',
      );
    if (settingsError !== '' && !isMedia)
      description = translate(
        'Automatic preview settings are unavailable. You can open the preview manually.',
        'Les réglages automatiques sont indisponibles. Vous pouvez ouvrir cet aperçu manuellement.',
      );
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
