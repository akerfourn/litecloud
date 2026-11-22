import { getLanguage, translate } from './language';
import { HttpError, responseError } from './api';

export interface UploadRequest {
  method: 'PUT' | 'MKCOL' | 'MOVE' | 'DELETE';
  path: string;
  headers: Record<string, string>;
  signal: AbortSignal;
  body?: Blob;
  progress?: (sent: number) => void;
  cleanup?: boolean;
}

export function sendUploadRequest(input: UploadRequest): Promise<void> {
  return new Promise((resolve, reject) => {
    input.signal.throwIfAborted();
    const request = new XMLHttpRequest();
    request.open(input.method, input.path);
    request.setRequestHeader('X-LiteCloud-Request', '1');
    request.setRequestHeader('Accept-Language', getLanguage());
    for (const [name, value] of Object.entries(input.headers))
      request.setRequestHeader(name, value);
    request.timeout = 3600000;
    if (input.cleanup === true) request.timeout = 5000;
    function abort() {
      request.abort();
    }
    function finish() {
      input.signal.removeEventListener('abort', abort);
    }
    request.upload.onprogress = (event) => {
      input.progress?.(event.loaded);
    };
    request.onload = () => {
      finish();
      if (request.status >= 200 && request.status < 300) {
        resolve();
        return;
      }
      if (request.status === 401 && input.cleanup !== true)
        window.dispatchEvent(new Event('litecloud-session-expired'));
      let payload: unknown = null;
      try {
        payload = JSON.parse(request.responseText) as unknown;
      } catch {
        // nginx can reject a request before LiteCloud and return an HTML error page.
      }
      reject(new HttpError(request.status, responseError(payload, request.status)));
    };
    request.onerror = () => {
      finish();
      reject(
        new HttpError(
          0,
          translate('The connection was interrupted.', 'La connexion a été interrompue.'),
        ),
      );
    };
    request.ontimeout = () => {
      finish();
      reject(
        new HttpError(408, translate('The upload timed out.', "Le délai d'envoi est dépassé.")),
      );
    };
    request.onabort = () => {
      finish();
      reject(new DOMException('Cancelled', 'AbortError'));
    };
    input.signal.addEventListener('abort', abort, { once: true });
    if (input.signal.aborted) {
      finish();
      reject(new DOMException('Cancelled', 'AbortError'));
      return;
    }
    try {
      request.send(input.body ?? null);
    } catch (error: unknown) {
      finish();
      if (error instanceof Error) reject(error);
      else
        reject(
          new HttpError(
            0,
            translate('Could not start the upload.', "Impossible de démarrer l'envoi."),
          ),
        );
    }
  });
}
