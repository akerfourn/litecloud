import type { FileEntry } from './api';
import type { IconName } from './icons';
import { hasSize } from './folder-sizes';
import { textLanguage } from './text-languages';

export type FileKind = 'folder' | 'image' | 'document' | 'video' | 'audio' | 'archive' | 'other';
export type FileCategory = 'all' | Exclude<FileKind, 'folder'>;
export type FileSort = 'name' | 'size' | 'modified';
export type FileView = 'list' | 'grid';

export const IMAGE_PREVIEW_LIMIT = 20 * 1024 * 1024;
export const TEXT_PREVIEW_LIMIT = 1024 * 1024;
export const PDF_PREVIEW_LIMIT = 10 * 1024 * 1024;
const images = new Set(['jpg', 'jpeg', 'png', 'webp', 'avif', 'gif', 'bmp']);
const videos = new Set(['mp4', 'webm', 'mov', 'mkv', 'avi', 'm4v', 'ogv']);
const audios = new Set(['mp3', 'wav', 'ogg', 'oga', 'opus', 'flac', 'm4a', 'aac', 'weba']);
const texts = new Set(['txt', 'md', 'csv', 'json', 'yaml', 'yml', 'toml', 'log', 'ini', 'xml']);
const documents = new Set([
  ...texts,
  'pdf',
  'doc',
  'docx',
  'odt',
  'xls',
  'xlsx',
  'ods',
  'ppt',
  'pptx',
  'epub',
]);
const collator = new Intl.Collator('fr-FR', { numeric: true, sensitivity: 'base' });

export function extension(name: string): string {
  const position = name.lastIndexOf('.');
  if (position <= 0) return '';
  return name.slice(position + 1).toLowerCase();
}

export function fileKind(entry: Pick<FileEntry, 'name' | 'is_directory'>): FileKind {
  if (entry.is_directory) return 'folder';
  const suffix = extension(entry.name);
  if (images.has(suffix)) return 'image';
  if (documents.has(suffix) || textLanguage(entry.name) !== null) return 'document';
  if (videos.has(suffix)) return 'video';
  if (audios.has(suffix)) return 'audio';
  if (['zip', '7z', 'gz', 'tar', 'rar', 'bz2', 'xz'].includes(suffix)) return 'archive';
  return 'other';
}

export function fileIcon(kind: FileKind): IconName {
  if (kind === 'other') return 'document';
  return kind;
}

export function previewType(entry: FileEntry): 'image' | 'text' | 'pdf' | 'audio' | 'video' | null {
  if (entry.is_directory || !Number.isFinite(entry.size) || entry.size < 0) return null;
  const suffix = extension(entry.name);
  if (images.has(suffix)) return 'image';
  if (suffix === 'pdf') return 'pdf';
  if (textLanguage(entry.name) !== null) return 'text';
  if (videos.has(suffix)) return 'video';
  if (audios.has(suffix)) return 'audio';
  return null;
}

function searchable(value: string): string {
  return value
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLocaleLowerCase('fr-FR');
}

export function visibleEntries(
  entries: FileEntry[],
  query: string,
  category: FileCategory,
  sort: FileSort,
): FileEntry[] {
  const normalized = searchable(query.trim());
  return entries
    .filter((entry) => {
      if (category !== 'all' && fileKind(entry) !== category) return false;
      return searchable(entry.name).includes(normalized);
    })
    .sort((left, right) => {
      if (left.is_directory !== right.is_directory)
        return Number(right.is_directory) - Number(left.is_directory);
      if (sort === 'size' && hasSize(left) !== hasSize(right))
        return Number(hasSize(right)) - Number(hasSize(left));
      if (sort === 'size' && left.size !== right.size) return right.size - left.size;
      if (sort === 'modified' && left.modified !== right.modified)
        return right.modified - left.modified;
      return collator.compare(left.name, right.name);
    });
}

export function contentUrl(path: string): string {
  return `/api/v1/content?path=${encodeURIComponent(path)}`;
}

export function mediaUrl(entry: Pick<FileEntry, 'path' | 'etag'>): string {
  return `/api/v1/media?path=${encodeURIComponent(entry.path)}&etag=${encodeURIComponent(entry.etag)}`;
}
