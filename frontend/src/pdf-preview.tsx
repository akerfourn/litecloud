import { translate, useLanguage } from './language';
import { useEffect, useRef, useState } from 'preact/hooks';
import type { FileEntry } from './api';
import { Icon } from './icons';
import { openPdf, type PdfSession } from './pdf-session';
import 'pdfjs-dist/web/pdf_viewer.css';
import type { PreviewSource } from './preview-source';

export default function PdfPreview({
  entry,
  source,
}: {
  entry: FileEntry;
  source?: PreviewSource | undefined;
}) {
  useLanguage();
  const container = useRef<HTMLDivElement>(null);
  const pages = useRef<HTMLDivElement>(null);
  const session = useRef<PdfSession | null>(null);
  const [count, setCount] = useState(0);
  const [page, setPage] = useState(1);
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');
  useEffect(() => {
    let cancelled = false;
    let current: PdfSession | null = null;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    async function load() {
      if (container.current === null || pages.current === null) return;
      current = await openPdf(entry, container.current, pages.current, setPage, source);
      if (cancelled) {
        await current.dispose();
        return;
      }
      session.current = current;
      timeout = setTimeout(() => {
        setError(
          translate(
            'The PDF took too long to load. Download it or try again.',
            'Le PDF met trop de temps à répondre. Vous pouvez le télécharger ou réessayer.',
          ),
        );
        void current?.dispose();
      }, 120000);
      const document = await current.ready;
      if (!cancelled) setCount(document.numPages);
      clearTimeout(timeout);
    }
    void load().catch((reason: unknown) => {
      clearTimeout(timeout);
      if (cancelled) return;
      let message = translate(
        'This PDF could not be displayed. You can download it to view it.',
        'Impossible d’afficher ce PDF. Vous pouvez le télécharger pour le consulter.',
      );
      if (
        reason instanceof Error &&
        'status' in reason &&
        reason.status === 401 &&
        source?.public !== true
      )
        window.dispatchEvent(new Event('litecloud-session-expired'));
      if (reason instanceof Error && 'status' in reason && reason.status === 412)
        message = translate(
          'The file changed. Refresh the folder before reopening it.',
          'Le fichier a changé. Actualisez le dossier avant de le rouvrir.',
        );
      if (reason instanceof Error && reason.name === 'PasswordException')
        message = translate(
          'This PDF is password-protected. Download it to open it.',
          'Ce PDF est protégé par un mot de passe. Téléchargez-le pour l’ouvrir.',
        );
      setError(message);
    });
    return () => {
      cancelled = true;
      clearTimeout(timeout);
      session.current = null;
      void current?.dispose();
    };
  }, [entry, source]);
  function previous() {
    if (session.current !== null) session.current.viewer.currentPageNumber = Math.max(1, page - 1);
  }
  function next() {
    if (session.current !== null)
      session.current.viewer.currentPageNumber = Math.min(count, page + 1);
  }
  function select(event: Event) {
    if (!(event.currentTarget instanceof HTMLInputElement)) return;
    const number = Number(event.currentTarget.value);
    if (Number.isInteger(number) && number >= 1 && number <= count && session.current !== null)
      session.current.viewer.currentPageNumber = number;
  }
  function zoomIn() {
    if (session.current !== null)
      session.current.viewer.currentScale = Math.min(4, session.current.viewer.currentScale * 1.2);
  }
  function zoomOut() {
    if (session.current !== null)
      session.current.viewer.currentScale = Math.max(
        0.25,
        session.current.viewer.currentScale / 1.2,
      );
  }
  function fit() {
    if (session.current !== null) session.current.viewer.currentScaleValue = 'page-width';
  }
  function changeQuery(event: Event) {
    if (event.currentTarget instanceof HTMLInputElement) setQuery(event.currentTarget.value);
  }
  function find(event: SubmitEvent) {
    event.preventDefault();
    session.current?.events.dispatch('find', {
      type: 'again',
      query,
      caseSensitive: false,
      entireWord: false,
      highlightAll: true,
      findPrevious: false,
    });
  }
  let feedback = null;
  if (count === 0)
    feedback = (
      <p className="pdf-status" role="status">
        {translate('Loading PDF…', 'Chargement du PDF…')}
      </p>
    );
  if (error !== '')
    feedback = (
      <p className="error pdf-status" role="alert">
        {error}
      </p>
    );
  return (
    <section className="pdf-preview" aria-label={translate('PDF viewer', 'Lecteur PDF')}>
      <div className="pdf-toolbar">
        <div className="button-row">
          <button
            className="icon-button"
            onClick={previous}
            disabled={page <= 1 || count === 0}
            aria-label={translate('Previous page', 'Page précédente')}
          >
            <Icon name="chevron-left" />
          </button>
          <label className="pdf-page-number">
            <span className="sr-only">{translate('PDF page', 'Page du PDF')}</span>
            <input
              type="number"
              min="1"
              max={count}
              value={page}
              onChange={select}
              disabled={count === 0}
            />{' '}
            / {count}
          </label>
          <button
            className="icon-button"
            onClick={next}
            disabled={page >= count}
            aria-label={translate('Next page', 'Page suivante')}
          >
            <Icon name="chevron" />
          </button>
        </div>
        <div className="button-row">
          <button
            className="icon-button"
            onClick={zoomOut}
            disabled={count === 0}
            aria-label={translate('Zoom out', 'Réduire le PDF')}
          >
            <Icon name="minus" />
          </button>
          <button onClick={fit} disabled={count === 0}>
            {translate('Fit width', 'Largeur')}
          </button>
          <button
            className="icon-button"
            onClick={zoomIn}
            disabled={count === 0}
            aria-label={translate('Zoom in', 'Agrandir le PDF')}
          >
            <Icon name="plus" />
          </button>
        </div>
        <form onSubmit={find} className="pdf-search">
          <input
            value={query}
            onInput={changeQuery}
            placeholder={translate('Search the PDF', 'Rechercher dans le PDF')}
            aria-label={translate('Search the PDF', 'Rechercher dans le PDF')}
          />
          <button
            type="submit"
            className="icon-button"
            disabled={count === 0 || query === ''}
            aria-label={translate('Search', 'Rechercher')}
          >
            <Icon name="search" />
          </button>
        </form>
      </div>
      <div className="pdf-stage">
        {feedback}
        <div ref={container} className="pdf-scroll-container" tabIndex={0}>
          <div ref={pages} className="pdfViewer" />
        </div>
      </div>
    </section>
  );
}
