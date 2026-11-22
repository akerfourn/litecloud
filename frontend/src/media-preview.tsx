import { getLanguage, translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import '@videojs/html/video/player';
import '@videojs/html/video/neutral-skin';
import '@videojs/html/audio/player';
import '@videojs/html/audio/neutral-skin';
import '@videojs/html/i18n/locales/fr';
import globalStylesUrl from '@videojs/html/global.css?url';
import { registerIcons } from '@videojs/html/icons';
import { airPlayExitIcon, spinnerIcon } from '@videojs/html/icons/neutral';
import { errorMessage, HttpError, responseError, type FileEntry } from './api';
import { mediaUrl } from './file-types';
import { FileSymbol } from './file-symbol';
import './media-preview.css';
import type { PreviewSource } from './preview-source';

interface MediaPreviewProps {
  entry: FileEntry;
  kind: 'audio' | 'video';
  source?: PreviewSource | undefined;
}

function installMediaStyles(): void {
  // Video.js normally injects this stylesheet inline; serve it from our origin for the CSP.
  if (document.getElementById('__media-styles') !== null) return;
  // These trusted, packaged SVGs contain inline animation CSS; keep their static paths.
  function staticIcon(svg: string): string {
    return svg.replace(/<style[^>]*>[\s\S]*?<\/style>/g, '').replace(/\sstyle="[^"]*"/g, '');
  }
  registerIcons('neutral', {
    'airplay-exit': staticIcon(airPlayExitIcon),
    spinner: staticIcon(spinnerIcon),
  });
  const stylesheet = document.createElement('link');
  stylesheet.id = '__media-styles';
  stylesheet.rel = 'stylesheet';
  stylesheet.href = globalStylesUrl;
  document.head.append(stylesheet);
}

export default function MediaPreview({ entry, kind, source: previewSource }: MediaPreviewProps) {
  const language = useLanguage();
  const host = useRef<HTMLDivElement>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  useEffect(() => {
    const container = host.current;
    if (container === null) return;
    const controller = new AbortController();
    let media: HTMLAudioElement | HTMLVideoElement | null = null;
    function loaded() {
      setLoading(false);
    }
    function playing() {
      setNotice('');
    }
    function failed() {
      setLoading(false);
      let message = translate(
        'Your browser cannot play this format or codec. You can download the file instead.',
        'Le navigateur ne peut pas lire ce format ou ce codec. Vous pouvez télécharger le fichier.',
      );
      if (media?.error?.code === MediaError.MEDIA_ERR_NETWORK)
        message = translate(
          'Playback was interrupted. Check your connection or reopen the file.',
          'La lecture a été interrompue. Vérifiez la connexion ou rouvrez le fichier.',
        );
      setError(message);
    }
    async function load(container: HTMLDivElement) {
      const source = previewSource?.mediaUrl ?? mediaUrl(entry);
      const response = await fetch(source, {
        method: 'HEAD',
        headers: { 'Accept-Language': getLanguage() },
        credentials: 'same-origin',
        signal: AbortSignal.any([controller.signal, AbortSignal.timeout(30000)]),
      });
      if (response.status === 401 && previewSource?.public !== true)
        window.dispatchEvent(new Event('litecloud-session-expired'));
      if (response.status === 412)
        throw new HttpError(
          412,
          translate(
            'The file changed. Refresh the folder before reopening it.',
            'Le fichier a changé. Actualisez le dossier avant de le rouvrir.',
          ),
        );
      if (!response.ok) throw new HttpError(response.status, responseError(null, response.status));
      if (controller.signal.aborted) return;
      installMediaStyles();
      const player = document.createElement(`${kind}-player`);
      const skin = document.createElement(`${kind}-neutral-skin`);
      const locale = document.createElement('media-i18n');
      locale.lang = getLanguage();
      player.setAttribute('aria-label', entry.name);
      media = document.createElement(kind);
      media.preload = 'metadata';
      media.disableRemotePlayback = true;
      media.setAttribute('aria-label', entry.name);
      if (media instanceof HTMLVideoElement) media.playsInline = true;
      media.addEventListener('loadedmetadata', loaded);
      media.addEventListener('playing', playing);
      media.addEventListener('error', failed);
      skin.append(media);
      player.append(skin);
      locale.append(player);
      container.append(locale);
      media.src = source;
      try {
        await media.play();
      } catch (reason: unknown) {
        if (controller.signal.aborted) return;
        if (reason instanceof DOMException && reason.name === 'NotAllowedError')
          setNotice(
            translate(
              "Press the player's play button to start.",
              'Appuyez sur le bouton de lecture du lecteur pour commencer.',
            ),
          );
        else if (!(reason instanceof DOMException && reason.name === 'AbortError')) failed();
      }
    }
    void load(container).catch((reason: unknown) => {
      if (controller.signal.aborted) return;
      setLoading(false);
      setError(errorMessage(reason));
    });
    return () => {
      controller.abort();
      if (media !== null) {
        media.removeEventListener('loadedmetadata', loaded);
        media.removeEventListener('playing', playing);
        media.removeEventListener('error', failed);
        media.pause();
        media.removeAttribute('src');
        media.load();
      }
      container.replaceChildren();
    };
  }, [entry, kind, previewSource]);
  useEffect(() => {
    const translations = host.current?.querySelector<HTMLElement>('media-i18n');
    if (translations !== null && translations !== undefined) translations.lang = language;
  }, [language]);
  let artwork = null;
  if (kind === 'audio')
    artwork = (
      <div className="audio-artwork">
        <FileSymbol entry={entry} large />
        <span>{entry.name}</span>
      </div>
    );
  let feedback = null;
  if (loading)
    feedback = <p role="status">{translate('Loading media…', 'Chargement du média…')}</p>;
  if (notice !== '') feedback = <p role="status">{notice}</p>;
  if (error !== '')
    feedback = (
      <p className="error" role="alert">
        {error}
      </p>
    );
  return (
    <section
      className="media-preview"
      data-kind={kind}
      aria-label={translate('Media player', 'Lecteur multimédia')}
    >
      {artwork}
      <div className="media-player-host" ref={host} />
      {feedback}
    </section>
  );
}
