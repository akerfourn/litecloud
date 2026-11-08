import type { FileEntry } from './api';
import { previewType } from './file-types';
import type { PreviewSettings } from './preview-settings';

export const MANUAL_IMAGE_LIMIT = 256 * 1024 * 1024;
export const MANUAL_TEXT_LIMIT = 8 * 1024 * 1024;

export function canAutoPreview(entry: FileEntry, settings: PreviewSettings | null): boolean {
  if (settings === null) return false;
  const kind = previewType(entry);
  let limit = 0;
  if (kind === 'image') limit = Math.min(settings.image_auto_bytes, MANUAL_IMAGE_LIMIT);
  if (kind === 'text') limit = Math.min(settings.text_auto_bytes, MANUAL_TEXT_LIMIT);
  if (kind === 'pdf') limit = settings.pdf_auto_bytes;
  return limit > 0 && entry.size <= limit;
}

export function canManualPreview(entry: FileEntry): boolean {
  const kind = previewType(entry);
  if (kind === 'image') return entry.size <= MANUAL_IMAGE_LIMIT;
  if (kind === 'text') return entry.size <= MANUAL_TEXT_LIMIT;
  return kind === 'pdf' || kind === 'audio' || kind === 'video';
}

export function galleryNeighbor(
  entries: FileEntry[],
  current: FileEntry,
  offset: number,
): FileEntry | null {
  const files = entries.filter((entry) => !entry.is_directory);
  const index = files.findIndex((entry) => entry.id === current.id && entry.path === current.path);
  if (index < 0) return null;
  return files[index + offset] ?? null;
}
