import type { PDFDocumentLoadingTask } from 'pdfjs-dist';
import type { EventBus, PDFViewer } from 'pdfjs-dist/types/web/pdf_viewer.component';
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { getLanguage } from './language';
import type { FileEntry } from './api';
import { contentUrl } from './file-types';
import type { PreviewSource } from './preview-source';

export interface PdfSession {
  viewer: PDFViewer;
  events: EventBus;
  loading: PDFDocumentLoadingTask;
  ready: PDFDocumentLoadingTask['promise'];
  dispose: () => Promise<void>;
}

export async function openPdf(
  entry: FileEntry,
  container: HTMLDivElement,
  viewerElement: HTMLDivElement,
  onPage: (page: number) => void,
  source?: PreviewSource,
): Promise<PdfSession> {
  // The viewer component consumes the core's global export; initialize it first.
  const pdf = await import('pdfjs-dist');
  const components = await import('pdfjs-dist/web/pdf_viewer.mjs');
  pdf.GlobalWorkerOptions.workerSrc = workerUrl;
  const assets = `${location.origin}/assets/pdfjs-${pdf.version}/`;
  const events = new components.EventBus();
  const links = new components.PDFLinkService({ eventBus: events });
  links.externalLinkEnabled = false;
  const find = new components.PDFFindController({ eventBus: events, linkService: links });
  const viewer = new components.PDFViewer({
    container,
    viewer: viewerElement,
    eventBus: events,
    linkService: links,
    findController: find,
    annotationMode: pdf.AnnotationMode.ENABLE,
    annotationEditorMode: pdf.AnnotationEditorType.DISABLE,
    imageResourcesPath: `${assets}images/`,
    maxCanvasPixels: 16_777_216,
  });
  links.setViewer(viewer);
  events.on('pagesinit', () => {
    viewer.currentScaleValue = 'page-width';
  });
  events.on('pagechanging', (event: { pageNumber: number }) => onPage(event.pageNumber));
  const loading = pdf.getDocument({
    url: source?.contentUrl ?? contentUrl(entry.path),
    httpHeaders: { 'Accept-Language': getLanguage(), 'If-Match': `"${entry.etag}"` },
    disableAutoFetch: true,
    disableStream: true,
    rangeChunkSize: 256 * 1024,
    cMapUrl: `${assets}cmaps/`,
    cMapPacked: true,
    standardFontDataUrl: `${assets}standard_fonts/`,
    wasmUrl: `${assets}wasm/`,
    iccUrl: `${assets}iccs/`,
    enableXfa: false,
    disableWorkerRendering: true,
    maxImageSize: 64_000_000,
  });
  let disposed = false;
  function ready(document: Awaited<typeof loading.promise>) {
    if (disposed) return;
    links.setDocument(document);
    viewer.setDocument(document);
  }
  const loaded = loading.promise.then((document) => {
    ready(document);
    return document;
  });
  async function dispose() {
    if (disposed) return;
    disposed = true;
    viewer.setDocument(null);
    links.setDocument(null);
    // Closing a document intentionally rejects its pending load promise.
    await Promise.allSettled([loaded, loading.destroy()]);
  }
  return { viewer, events, loading, ready: loaded, dispose };
}
