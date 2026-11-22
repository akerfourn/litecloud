import { translate } from './language';
import { HttpError, formatSize } from './api';
import { sendUploadRequest, type UploadRequest } from './upload-request';

export interface UploadLimits {
  max_file_bytes: number;
  max_chunks: number;
}

export interface UploadPolicy {
  threshold: number;
  chunkBytes: number;
  minimumChunkBytes: number;
}

export const UPLOAD_POLICY: UploadPolicy = {
  threshold: 32 * 1024 * 1024,
  chunkBytes: 8 * 1024 * 1024,
  minimumChunkBytes: 256 * 1024,
};

export interface UploadProgress {
  progress: number;
  status: 'uploading' | 'finalizing';
  message: string;
}

interface UploadInput {
  id: string;
  file: File;
  path: string;
  username: string;
  limits: UploadLimits;
  signal: AbortSignal;
  update: (progress: UploadProgress) => void;
}

interface UploadDependencies {
  request: (input: UploadRequest) => Promise<void>;
  wait: (milliseconds: number, signal: AbortSignal) => Promise<void>;
  policy: UploadPolicy;
}

function wait(milliseconds: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    signal.throwIfAborted();
    function abort() {
      clearTimeout(timer);
      reject(new DOMException('Cancelled', 'AbortError'));
    }
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', abort);
      resolve();
    }, milliseconds);
    signal.addEventListener('abort', abort, { once: true });
  });
}

function isTransient(error: unknown): error is HttpError {
  return error instanceof HttpError && [0, 408, 429, 502, 503, 504].includes(error.status);
}

async function sendPart(
  request: UploadRequest,
  update: (message: string) => void,
  dependencies: UploadDependencies,
): Promise<void> {
  for (let attempt = 0; ; attempt += 1) {
    request.signal.throwIfAborted();
    try {
      await dependencies.request(request);
      return;
    } catch (error: unknown) {
      if (attempt >= 2 || !isTransient(error) || request.signal.aborted) throw error;
      update(
        translate(
          `Connection interrupted. Retry ${attempt + 1}/2…`,
          `Connexion interrompue, nouvelle tentative ${attempt + 1}/2…`,
        ),
      );
      await dependencies.wait(1000 * (attempt + 1), request.signal);
    }
  }
}

async function sendChunks(input: UploadInput, dependencies: UploadDependencies): Promise<void> {
  const { file, path, username, id, signal, update, limits } = input;
  const collection = `/remote.php/dav/uploads/${encodeURIComponent(username)}/web-${id}`;
  const encodedPath = path.split('/').map(encodeURIComponent).join('/');
  const headers = {
    Destination: `/remote.php/dav/files/${encodeURIComponent(username)}/${encodedPath}`,
    'OC-Total-Length': String(file.size),
  };
  let created = true;
  try {
    await dependencies.request({ method: 'MKCOL', path: collection, headers, signal });
    let offset = 0;
    let part = 1;
    let chunkBytes = dependencies.policy.chunkBytes;
    while (offset < file.size) {
      signal.throwIfAborted();
      const remainingParts = Math.ceil((file.size - offset) / chunkBytes);
      if (part + remainingParts - 1 > limits.max_chunks)
        throw new HttpError(
          413,
          translate(
            'The proxy limit requires too many chunks for this file.',
            'La limite du proxy impose trop de fragments pour ce fichier.',
          ),
        );
      const body = file.slice(offset, Math.min(file.size, offset + chunkBytes));
      const message = `Fragment ${part} · ${formatSize(chunkBytes)} maximum`;
      update({ progress: offset / file.size, status: 'uploading', message });
      try {
        await sendPart(
          {
            method: 'PUT',
            path: `${collection}/${String(part).padStart(5, '0')}`,
            headers,
            signal,
            body,
            progress: (sent) =>
              update({
                progress: Math.min(offset + sent, file.size) / file.size,
                status: 'uploading',
                message,
              }),
          },
          (message) => update({ progress: offset / file.size, status: 'uploading', message }),
          dependencies,
        );
      } catch (error: unknown) {
        if (!(error instanceof HttpError) || error.status !== 413) throw error;
        if (chunkBytes <= dependencies.policy.minimumChunkBytes)
          throw new HttpError(
            413,
            translate(
              'The proxy rejected even the smallest chunks. Check its configuration.',
              'Le proxy refuse même les petits fragments. Vérifiez sa configuration.',
            ),
          );
        chunkBytes = Math.max(dependencies.policy.minimumChunkBytes, Math.floor(chunkBytes / 2));
        continue;
      }
      offset += body.size;
      part += 1;
    }
    signal.throwIfAborted();
    update({
      progress: 1,
      status: 'finalizing',
      message: translate(
        'Assembling and saving the file…',
        'Assemblage et enregistrement du fichier…',
      ),
    });
    // Never retry publication blindly: the file may already exist if its response was lost.
    try {
      await dependencies.request({
        method: 'MOVE',
        path: `${collection}/.file`,
        headers: { ...headers, 'If-None-Match': '*', Overwrite: 'F' },
        signal,
      });
    } catch (error: unknown) {
      if (isTransient(error))
        throw new HttpError(
          error.status,
          translate(
            'Finalization was not confirmed. Refresh the folder before uploading again.',
            "La finalisation n'a pas été confirmée. Actualisez le dossier avant un nouvel envoi.",
          ),
        );
      throw error;
    }
    created = false;
  } finally {
    if (created) {
      try {
        await dependencies.request({
          method: 'DELETE',
          path: collection,
          headers: {},
          signal: AbortSignal.timeout(5000),
          cleanup: true,
        });
      } catch (error: unknown) {
        if (!(error instanceof HttpError) || error.status !== 404)
          console.warn(
            translate(
              'Cleanup failed. Temporary chunks may remain on the server.',
              'Le nettoyage du transfert est indisponible ; des fragments temporaires peuvent rester sur le serveur.',
            ),
          );
      }
    }
  }
}

export async function transferUpload(
  input: UploadInput,
  dependencies: UploadDependencies = { request: sendUploadRequest, wait, policy: UPLOAD_POLICY },
): Promise<void> {
  const { file, signal, update, limits } = input;
  signal.throwIfAborted();
  if (
    !Number.isFinite(limits.max_file_bytes) ||
    limits.max_file_bytes <= 0 ||
    !Number.isInteger(limits.max_chunks) ||
    limits.max_chunks <= 0
  )
    throw new HttpError(
      502,
      translate(
        'The server returned invalid upload limits.',
        "Les limites d'envoi du serveur sont invalides.",
      ),
    );
  if (file.size > limits.max_file_bytes)
    throw new HttpError(
      413,
      translate(
        `This file exceeds the server limit (${formatSize(limits.max_file_bytes)}).`,
        `Ce fichier dépasse la limite du serveur (${formatSize(limits.max_file_bytes)}).`,
      ),
    );
  if (file.size < dependencies.policy.threshold) {
    try {
      await dependencies.request({
        method: 'PUT',
        path: `/api/v1/content?path=${encodeURIComponent(input.path)}`,
        headers: { 'If-None-Match': '*' },
        signal,
        body: file,
        progress: (sent) => {
          const progress = Math.min(sent / Math.max(1, file.size), 1);
          let status: UploadProgress['status'] = 'uploading';
          let message = '';
          if (progress === 1) {
            status = 'finalizing';
            message = translate('Saving the file…', 'Enregistrement du fichier…');
          }
          update({ progress, status, message });
        },
      });
      return;
    } catch (error: unknown) {
      if (!(error instanceof HttpError) || error.status !== 413 || file.size === 0) throw error;
    }
  }
  await sendChunks(input, dependencies);
}
