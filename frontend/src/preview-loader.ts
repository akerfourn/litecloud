import { getLanguage, translate } from './language';
import { HttpError, responseError, type FileEntry } from './api';
import {
  contentUrl,
  extension,
  previewType,
  IMAGE_PREVIEW_LIMIT,
  TEXT_PREVIEW_LIMIT,
} from './file-types';
import { MANUAL_IMAGE_LIMIT, MANUAL_TEXT_LIMIT } from './preview-policy';
import type { PreviewSource } from './preview-source';

export interface ImagePreview {
  kind: 'image';
  blob: Blob;
}
export interface TextPreview {
  kind: 'text';
  text: string;
}
export type PreviewContent = ImagePreview | TextPreview;

const imageTypes: Record<string, string> = {
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  png: 'image/png',
  gif: 'image/gif',
  webp: 'image/webp',
  avif: 'image/avif',
  bmp: 'image/bmp',
};

async function boundedBytes(response: Response, maximum: number): Promise<Uint8Array<ArrayBuffer>> {
  if (response.body === null)
    throw new HttpError(
      502,
      translate(
        'The file response could not be read.',
        'Le fichier ne contient pas de réponse lisible.',
      ),
    );
  const reader = response.body.getReader();
  const chunks: Uint8Array[] = [];
  let received = 0;
  try {
    while (true) {
      const chunk = await reader.read();
      if (chunk.done) break;
      received += chunk.value.byteLength;
      if (received > maximum)
        throw new HttpError(
          413,
          translate(
            'This file exceeds the preview limit.',
            "Ce fichier dépasse la limite de l'aperçu.",
          ),
        );
      chunks.push(chunk.value);
    }
  } finally {
    await reader.cancel().catch(() => undefined);
    reader.releaseLock();
  }
  const bytes = new Uint8Array(received);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return bytes;
}

export async function loadPreview(
  entry: FileEntry,
  signal: AbortSignal,
  maximum?: number,
  source?: PreviewSource,
): Promise<PreviewContent> {
  const kind = previewType(entry);
  if (kind !== 'image' && kind !== 'text')
    throw new HttpError(
      415,
      translate(
        'There is no preview for this file. You can download it.',
        "L'aperçu n'est pas disponible pour ce fichier. Vous pouvez le télécharger.",
      ),
    );
  const response = await fetch(source?.contentUrl ?? contentUrl(entry.path), {
    credentials: 'same-origin',
    signal,
    headers: { 'Accept-Language': getLanguage(), 'If-Match': `"${entry.etag}"` },
  });
  if (response.status === 401 && source?.public !== true)
    window.dispatchEvent(new Event('litecloud-session-expired'));
  if (!response.ok) {
    const payload: unknown = await response.json().catch(() => null);
    throw new HttpError(response.status, responseError(payload, response.status));
  }
  if (response.headers.get('etag') !== `"${entry.etag}"`) {
    await response.body?.cancel();
    throw new HttpError(
      412,
      translate(
        'The file changed. Refresh the folder before reopening it.',
        'Le fichier a changé. Actualisez le dossier avant de le rouvrir.',
      ),
    );
  }
  let hardLimit = MANUAL_TEXT_LIMIT;
  if (kind === 'image') hardLimit = MANUAL_IMAGE_LIMIT;
  let automaticLimit = TEXT_PREVIEW_LIMIT;
  if (kind === 'image') automaticLimit = IMAGE_PREVIEW_LIMIT;
  const limit = Math.min(maximum ?? automaticLimit, hardLimit);
  const declared = response.headers.get('content-length');
  if (declared !== null && Number(declared) > limit) {
    await response.body?.cancel();
    throw new HttpError(
      413,
      translate(
        'This file exceeds the preview limit.',
        "Ce fichier dépasse la limite de l'aperçu.",
      ),
    );
  }
  const bytes = await boundedBytes(response, limit);
  if (kind === 'image')
    return {
      kind,
      blob: new Blob([bytes], { type: imageTypes[extension(entry.name)] ?? 'image/jpeg' }),
    };
  try {
    return { kind, text: new TextDecoder('utf-8', { fatal: true }).decode(bytes) };
  } catch {
    throw new HttpError(
      415,
      translate(
        'The file is not readable UTF-8 text. You can download it.',
        "Ce fichier n'est pas un texte UTF-8 lisible. Vous pouvez le télécharger.",
      ),
    );
  }
}
